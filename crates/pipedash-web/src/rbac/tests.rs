use std::env::VarError;
use std::ffi::OsString;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{
    HeaderMap,
    HeaderName,
    HeaderValue,
    Method,
    Request,
    StatusCode,
};
use axum::routing::get;
use axum::{
    Extension,
    Router,
};
use pipedash_core::infrastructure::database::DatabasePool;
use tower::ServiceExt;

use super::resolve::{
    enforce,
    resolve,
    CurrentUser,
    RbacConfig,
};
use super::rules::{
    allows,
    normalize_path,
    Role,
};
use crate::state::AppState;
use crate::test_support;
use crate::ws::event_bus::WebSocketEventBus;

fn needed(method: Method, path: &str) -> Option<Role> {
    [Role::Viewer, Role::Operator, Role::Admin]
        .into_iter()
        .find(|role| allows(*role, &method, path).is_ok())
}

#[test]
fn minimum_role_per_route() {
    let cases = [
        (Method::GET, "/api/v1/pipelines/cached", Role::Viewer),
        (Method::POST, "/api/v1/refresh/all", Role::Viewer),
        (Method::POST, "/api/v1/providers/7/refresh", Role::Viewer),
        (Method::POST, "/api/v1/pipelines/a/runs/query", Role::Viewer),
        (Method::POST, "/api/v1/pipelines/a/trigger", Role::Operator),
        (
            Method::POST,
            "/api/v1/pipelines/a/trigger/prepare",
            Role::Operator,
        ),
        (
            Method::POST,
            "/api/v1/pipelines/a/runs/3/cancel",
            Role::Operator,
        ),
        (
            Method::POST,
            "/api/v1/pipelines/a/runs/3/jobs/9/rerun",
            Role::Operator,
        ),
        (
            Method::POST,
            "/api/v1/pipelines/cancel-runs",
            Role::Operator,
        ),
        (Method::POST, "/api/v1/pipelines/a/enable", Role::Operator),
        (Method::POST, "/api/v1/providers/draft", Role::Admin),
        (Method::DELETE, "/api/v1/providers/7", Role::Admin),
        (Method::GET, "/api/v1/providers/7", Role::Admin),
        (Method::GET, "/api/v1/providers/export", Role::Admin),
        (Method::GET, "/api/v1/storage/config", Role::Admin),
        (Method::GET, "/api/v1/push/subscriptions", Role::Admin),
        (Method::GET, "/api/v1/push/relay", Role::Viewer),
        (Method::PUT, "/api/v1/pipeline-views/order", Role::Admin),
        (Method::GET, "/api/v1/users", Role::Admin),
        (Method::POST, "/api/v1/providers/x/y/refresh", Role::Admin),
        (Method::POST, "/api/v1/providers//refresh", Role::Admin),
        (Method::GET, "/api/v1/pipelines/../storage/x", Role::Admin),
        (
            Method::GET,
            "/api/v1/pipelines/%2e%2e/storage/x",
            Role::Admin,
        ),
        (Method::GET, "/api/v1/providers%2Fexport", Role::Admin),
        (Method::GET, "/api/v1/storage%2Fconfig", Role::Admin),
        (Method::POST, "/api/v1/providers/7/refresh/", Role::Viewer),
        (
            Method::POST,
            "/api/v1/pipelines/cancellation-targets",
            Role::Operator,
        ),
        (
            Method::POST,
            "/api/v1/pipelines/a/runs/3/force-cancel",
            Role::Operator,
        ),
        (
            Method::POST,
            "/api/v1/pipelines/a/runs/3/review",
            Role::Operator,
        ),
        (
            Method::POST,
            "/api/v1/pipelines/a/runs/3/rerun",
            Role::Operator,
        ),
        (
            Method::POST,
            "/api/v1/pipelines/a/runs/3/rerun-failed-jobs",
            Role::Operator,
        ),
        (Method::HEAD, "/api/v1/pipelines/cached", Role::Viewer),
        (Method::OPTIONS, "/api/v1/pipelines/cached", Role::Viewer),
        (Method::GET, "/api/v1/providers/7/", Role::Admin),
        (Method::GET, "/api/v1/me", Role::Viewer),
        (Method::GET, "/api/v1/ws", Role::Viewer),
        (Method::POST, "/api/v1/devices/pairing", Role::Admin),
        (Method::POST, "/api/v1/notifications/center", Role::Viewer),
        (Method::POST, "/api/v1/notifications/center/", Role::Viewer),
        (Method::POST, "/api/v1/notifications/center/x", Role::Admin),
        (Method::POST, "/api/v1/notifications/centerx", Role::Admin),
        (Method::POST, "/api/v1/notifications/center//", Role::Admin),
        (
            Method::POST,
            "/api/v1/notifications/center/%2e%2e/x",
            Role::Admin,
        ),
        (Method::PUT, "/api/v1/notifications/center", Role::Admin),
    ];

    for (method, path, role) in cases {
        assert_eq!(needed(method.clone(), path), Some(role), "{method} {path}");
    }
}

#[test]
fn a_refusal_names_the_needed_role() {
    assert_eq!(
        allows(Role::Viewer, &Method::POST, "/api/v1/pipelines/a/trigger"),
        Err(Role::Operator)
    );
    assert_eq!(
        allows(Role::Viewer, &Method::POST, "/api/v1/providers/draft"),
        Err(Role::Admin)
    );
    assert_eq!(
        allows(Role::Operator, &Method::POST, "/api/v1/providers/draft"),
        Err(Role::Admin)
    );
    for role in [Role::Viewer, Role::Operator] {
        assert_eq!(
            allows(role, &Method::POST, "/api/v1/devices/pairing"),
            Err(Role::Admin)
        );
    }
    assert_eq!(
        allows(Role::Admin, &Method::POST, "/api/v1/devices/pairing"),
        Ok(())
    );
    assert_eq!(
        allows(Role::Operator, &Method::POST, "/api/v1/pipelines/a/trigger"),
        Ok(())
    );
    for role in [Role::Viewer, Role::Operator, Role::Admin] {
        assert_eq!(
            allows(role, &Method::POST, "/api/v1/notifications/center"),
            Ok(())
        );
    }
    for role in [Role::Viewer, Role::Operator] {
        for path in [
            "/api/v1/notifications/center/x",
            "/api/v1/notifications/centerx",
        ] {
            assert_eq!(allows(role, &Method::POST, path), Err(Role::Admin));
        }
    }
}

#[test]
fn permissions_follow_the_role() {
    let flags = |role: Role| {
        let can = role.permissions();
        (can.operate, can.configure, can.manage_users)
    };

    assert_eq!(flags(Role::Viewer), (false, false, false));
    assert_eq!(flags(Role::Operator), (true, false, false));
    assert_eq!(flags(Role::Admin), (true, true, true));
}

#[test]
fn lowercase_method_needs_admin() {
    let method = Method::from_bytes(b"get").unwrap();
    assert_eq!(
        allows(Role::Operator, &method, "/api/v1/pipelines/cached"),
        Err(Role::Admin)
    );
}

#[test]
fn paths_outside_api_are_open() {
    assert_eq!(allows(Role::Viewer, &Method::GET, "/index.html"), Ok(()));
}

#[test]
fn normalize_rejects_tricks() {
    assert_eq!(normalize_path("/a/b/").as_deref(), Some("/a/b"));
    assert_eq!(normalize_path("/a//b"), None);
    assert_eq!(normalize_path("/a/b//"), None);
    assert_eq!(normalize_path("/a/../b"), None);
    assert_eq!(normalize_path("/a/%2e%2E/b"), None);
    assert_eq!(normalize_path("/a/%ff"), None);
    assert_eq!(normalize_path("/a/b%2Fc").as_deref(), Some("/a/b/c"));
}

#[test]
fn role_text_round_trips() {
    assert_eq!("operator".parse::<Role>(), Ok(Role::Operator));
    assert_eq!(Role::Admin.to_string(), "admin");
    assert!("root".parse::<Role>().is_err());
    assert!(Role::Viewer < Role::Operator && Role::Operator < Role::Admin);
    assert_eq!(serde_json::to_string(&Role::Viewer).unwrap(), "\"viewer\"");
}

const SECRET: &str = "proxy-secret";
const SECRET_HEADER: &str = "X-Pipedash-Proxy-Secret";
const EMAIL_HEADER: &str = "X-Forwarded-Email";

fn config() -> Option<RbacConfig> {
    RbacConfig::parse(SECRET, None, " Boss@7-Eleven.vn ,, ,ops@x.vn ").unwrap()
}

fn set(value: &str) -> Result<String, VarError> {
    Ok(value.into())
}

fn unset() -> Result<String, VarError> {
    Err(VarError::NotPresent)
}

fn not_unicode() -> Result<String, VarError> {
    Err(VarError::NotUnicode(OsString::from("not unicode")))
}

fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
    let mut map = HeaderMap::new();
    for (name, value) in pairs {
        map.append(
            HeaderName::from_bytes(name.as_bytes()).unwrap(),
            HeaderValue::from_str(value).unwrap(),
        );
    }
    map
}

fn proxied(email: &str) -> HeaderMap {
    headers(&[(SECRET_HEADER, SECRET), (EMAIL_HEADER, email)])
}

fn user(email: &str, role: Role, locked: bool) -> Option<CurrentUser> {
    Some(CurrentUser {
        email: email.into(),
        role,
        locked,
    })
}

#[test]
fn roles_stay_off_without_a_secret() {
    assert!(RbacConfig::from_vars(unset(), unset(), set("a@x.vn"))
        .unwrap()
        .is_none());
    assert!(RbacConfig::from_vars(set(""), unset(), unset())
        .unwrap()
        .is_none());
    assert!(
        RbacConfig::from_vars(set("  "), set("X-Forwarded-Email"), unset())
            .unwrap()
            .is_none()
    );
    assert!(RbacConfig::from_vars(set(SECRET), unset(), unset())
        .unwrap()
        .is_some());
    assert!(
        RbacConfig::from_vars(set(SECRET), set("X-Auth-Request-Email"), set("a@x.vn"))
            .unwrap()
            .is_some()
    );
}

#[test]
fn invalid_role_trust_config_is_an_error() {
    let cases = [
        (set(SECRET), set("bad header"), unset()),
        (unset(), set("bad header"), unset()),
        (not_unicode(), unset(), unset()),
        (set(SECRET), not_unicode(), unset()),
        (set(SECRET), unset(), not_unicode()),
        (unset(), unset(), not_unicode()),
    ];

    for (secret, header, admins) in cases {
        let label = format!("{secret:?} {header:?} {admins:?}");
        assert!(
            RbacConfig::from_vars(secret, header, admins).is_err(),
            "{label}"
        );
    }
}

#[tokio::test]
async fn a_proxied_email_is_normalized_and_starts_as_viewer() {
    let host = test_support::server("rbac-first-viewer").await;
    let state = host.state.clone().with_rbac(config());

    let resolved = resolve(&state, &proxied(" Ana@7-Eleven.VN ")).await;

    assert_eq!(resolved, Ok(user("ana@7-eleven.vn", Role::Viewer, false)));
    let row = state
        .core()
        .await
        .unwrap()
        .user_roles()
        .get("ana@7-eleven.vn")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.role, "viewer");
    assert!(row.last_seen_at.is_some());
}

#[tokio::test]
async fn a_stored_role_is_used() {
    let host = test_support::server("rbac-stored-role").await;
    let state = host.state.clone().with_rbac(config());
    let roles = state.core().await.unwrap().user_roles();
    roles
        .set_role("op@7-eleven.vn", "operator", "boss@7-eleven.vn")
        .await
        .unwrap();

    let resolved = resolve(&state, &proxied("OP@7-eleven.vn")).await;

    assert_eq!(resolved, Ok(user("op@7-eleven.vn", Role::Operator, false)));
}

#[tokio::test]
async fn a_config_admin_is_locked_admin_without_a_row() {
    let host = test_support::server("rbac-config-admin").await;
    let state = host.state.clone().with_rbac(config());

    let resolved = resolve(&state, &proxied("boss@7-ELEVEN.vn")).await;

    assert_eq!(resolved, Ok(user("boss@7-eleven.vn", Role::Admin, true)));
    let roles = state.core().await.unwrap().user_roles();
    assert_eq!(roles.get("boss@7-eleven.vn").await.unwrap(), None);
}

#[tokio::test]
async fn a_custom_email_header_replaces_the_default() {
    let host = test_support::server("rbac-custom-header").await;
    let custom = RbacConfig::parse(SECRET, Some("X-Auth-Request-Email"), "").unwrap();
    let state = host.state.clone().with_rbac(custom);

    let default_only = resolve(&state, &proxied("ana@x.vn")).await;
    let custom_header = headers(&[
        (SECRET_HEADER, SECRET),
        ("x-auth-request-email", "ana@x.vn"),
    ]);

    assert_eq!(default_only, Err(StatusCode::FORBIDDEN));
    assert_eq!(
        resolve(&state, &custom_header).await,
        Ok(user("ana@x.vn", Role::Viewer, false))
    );
}

#[tokio::test]
async fn requests_without_the_secret_are_not_proxied() {
    let host = test_support::server("rbac-not-proxied").await;
    let state = host.state.clone().with_rbac(config());
    let cases = [
        headers(&[(EMAIL_HEADER, "boss@7-eleven.vn")]),
        headers(&[(SECRET_HEADER, "wrong"), (EMAIL_HEADER, "boss@7-eleven.vn")]),
        headers(&[(SECRET_HEADER, "proxy-secre"), (EMAIL_HEADER, "a@x.vn")]),
        headers(&[(SECRET_HEADER, "proxy-secret2"), (EMAIL_HEADER, "a@x.vn")]),
        headers(&[(SECRET_HEADER, "PROXY-SECRET"), (EMAIL_HEADER, "a@x.vn")]),
        headers(&[(SECRET_HEADER, ""), (EMAIL_HEADER, "a@x.vn")]),
    ];

    for case in cases {
        assert_eq!(resolve(&state, &case).await, Ok(None), "{case:?}");
    }
    let roles = state.core().await.unwrap().user_roles();
    assert!(roles.list().await.unwrap().is_empty());
}

#[tokio::test]
async fn roles_off_ignores_an_empty_secret_header() {
    let host = test_support::server("rbac-roles-off").await;
    assert!(host.state.rbac().is_none());
    let cases = [
        headers(&[(SECRET_HEADER, ""), (EMAIL_HEADER, "boss@7-eleven.vn")]),
        headers(&[(EMAIL_HEADER, "boss@7-eleven.vn")]),
    ];

    for case in cases {
        assert_eq!(resolve(&host.state, &case).await, Ok(None), "{case:?}");
    }
}

#[tokio::test]
async fn a_proxied_request_needs_one_usable_email() {
    let host = test_support::server("rbac-bad-email").await;
    let state = host.state.clone().with_rbac(config());
    let cases = [
        headers(&[(SECRET_HEADER, SECRET)]),
        proxied(""),
        proxied("   "),
        proxied("a@x.vn, b@x.vn"),
        proxied("boss@7-eleven.vn,"),
        headers(&[
            (SECRET_HEADER, SECRET),
            (EMAIL_HEADER, "a@x.vn"),
            (EMAIL_HEADER, "b@x.vn"),
        ]),
    ];

    for case in cases {
        assert_eq!(
            resolve(&state, &case).await,
            Err(StatusCode::FORBIDDEN),
            "{case:?}"
        );
    }
}

#[tokio::test]
async fn a_failing_role_store_grants_no_role() {
    let host = test_support::server("rbac-store-error").await;
    let state = host.state.clone().with_rbac(config());
    let DatabasePool::Sqlite(pool) = state
        .core()
        .await
        .unwrap()
        .provider_service
        .repository()
        .cache_pool()
        .clone()
    else {
        panic!("expected a SQLite pool");
    };
    pool.close().await;

    assert_eq!(
        resolve(&state, &proxied("ana@x.vn")).await,
        Err(StatusCode::SERVICE_UNAVAILABLE)
    );
    assert_eq!(
        resolve(&state, &proxied("boss@7-eleven.vn")).await,
        Ok(user("boss@7-eleven.vn", Role::Admin, true))
    );
}

#[tokio::test]
async fn a_missing_core_grants_no_role() {
    let state = AppState::setup_mode(Arc::new(WebSocketEventBus::new()), test_support::registry())
        .with_rbac(config());

    assert_eq!(
        resolve(&state, &proxied("ana@x.vn")).await,
        Err(StatusCode::SERVICE_UNAVAILABLE)
    );
}

async fn seen_email(user: Option<Extension<CurrentUser>>) -> String {
    user.map(|Extension(user)| user.email).unwrap_or_default()
}

#[tokio::test]
async fn the_websocket_path_carries_the_resolved_user() {
    let host = test_support::server("rbac-ws").await;
    let state = host.state.clone().with_rbac(config());
    let app = Router::new()
        .route("/api/v1/ws", get(seen_email))
        .layer(axum::middleware::from_fn_with_state(state, enforce));

    let mut proxied_request = Request::get("/api/v1/ws");
    for (name, value) in &proxied("Ana@x.vn") {
        proxied_request = proxied_request.header(name, value);
    }
    let proxied_response = app
        .clone()
        .oneshot(proxied_request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let plain_response = app
        .oneshot(Request::get("/api/v1/ws").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(proxied_response.status(), StatusCode::OK);
    let body = axum::body::to_bytes(proxied_response.into_body(), usize::MAX)
        .await
        .unwrap();
    assert_eq!(&body[..], b"ana@x.vn");
    let body = axum::body::to_bytes(plain_response.into_body(), usize::MAX)
        .await
        .unwrap();
    assert!(body.is_empty());
}
