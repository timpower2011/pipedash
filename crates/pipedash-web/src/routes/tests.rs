use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::extract::State;
use axum::http::{
    Method,
    Request,
    StatusCode,
};
use axum::Json;
use pipedash_core::infrastructure::{
    PipedashConfig,
    StorageBackendType,
    StorageManager,
};
use pipedash_core::{
    CoreContext,
    ProviderConfig,
};
use serde_json::{
    json,
    Value,
};
use tokio::sync::Notify;
use tower::ServiceExt;

use super::*;
use crate::rbac::resolve::RbacConfig;
use crate::ws::event_bus::WebSocketEventBus;

#[derive(Clone)]
struct GatedStub {
    received: Arc<Notify>,
    release: Arc<Notify>,
}

async fn gated_runs(State(stub): State<GatedStub>) -> Json<Value> {
    stub.received.notify_one();
    stub.release.notified().await;
    stub.release.notify_one();

    Json(json!({ "runs": [{ "number": 1, "status": "success" }] }))
}

async fn post_status(app: &Router, uri: &str) -> (StatusCode, Value) {
    let response = app
        .clone()
        .oneshot(Request::post(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();

    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

#[tokio::test]
async fn refresh_all_does_not_hold_the_state_lock() {
    let _env = CONFIG_ENV.lock().await;
    let data_dir =
        std::env::temp_dir().join(format!("pipedash-refresh-lock-{}", std::process::id()));
    std::env::set_var("PIPEDASH_CONFIG_PATH", data_dir.join("config.toml"));
    let mut config = PipedashConfig::default();
    config.storage.backend = StorageBackendType::Sqlite;
    config.storage.data_dir = data_dir.display().to_string();
    config.storage.vault_password = Some("vault-password".into());
    let storage_manager = StorageManager::from_config(config, false).await.unwrap();

    let stub = GatedStub {
        received: Arc::new(Notify::new()),
        release: Arc::new(Notify::new()),
    };
    let server = Router::new()
        .route("/runs", get(gated_runs))
        .with_state(stub.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server_url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, server).await.unwrap() });

    let provider = ProviderConfig {
        id: None,
        name: "stub".into(),
        provider_type: "stub".into(),
        token: String::new(),
        config: [("server_url".to_string(), server_url)].into(),
        refresh_interval: 30,
        version: None,
    };
    let provider_id = storage_manager
        .config_backend()
        .create_provider(&provider)
        .await
        .unwrap();
    storage_manager
        .token_store()
        .await
        .store_token(provider_id, "stub-token")
        .await
        .unwrap();

    let ws_event_bus = Arc::new(WebSocketEventBus::new());
    let core = CoreContext::with_storage_manager(
        &storage_manager,
        ws_event_bus.clone(),
        crate::test_support::registry(),
    )
    .await
    .unwrap();
    core.refresh_manager.start().await;
    let state = AppState::initialized(
        ws_event_bus,
        core,
        storage_manager,
        crate::test_support::registry(),
    );
    let app = Router::new()
        .nest("/refresh", refresh::router())
        .nest("/vault", vault::router())
        .with_state(state);

    let refresh = tokio::spawn({
        let app = app.clone();
        async move { post_status(&app, "/refresh/all").await }
    });
    tokio::time::timeout(Duration::from_secs(10), stub.received.notified())
        .await
        .expect("refresh_all did not reach the provider");

    let (lock_status, _) =
        tokio::time::timeout(Duration::from_secs(2), post_status(&app, "/vault/lock"))
            .await
            .expect("vault lock blocked while refresh_all was in flight");
    stub.release.notify_one();
    tokio::time::timeout(Duration::from_secs(30), refresh)
        .await
        .expect("refresh_all did not finish")
        .unwrap();
    let _ = std::fs::remove_dir_all(&data_dir);

    assert_eq!(lock_status, StatusCode::OK);
    let (after_lock, body) = post_status(&app, "/refresh/all").await;
    assert_eq!(after_lock, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["code"], "NOT_INITIALIZED");
    let status = app
        .clone()
        .oneshot(Request::get("/vault/status").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(status.status(), StatusCode::OK);
    let status = axum::body::to_bytes(status.into_body(), usize::MAX)
        .await
        .unwrap();
    let status: Value = serde_json::from_slice(&status).unwrap();
    assert_eq!(status["is_unlocked"], false);
    assert_eq!(status["backend"], "sqlite");
}

const PROXY_SECRET: &str = "proxy-secret";
const API_TOKEN: &str = "vault-token";

fn roles_on(state: &AppState) -> Router {
    let config = RbacConfig::parse(PROXY_SECRET, None, "boss@x.vn").unwrap();
    let state = state.clone().with_rbac(config);
    state.set_api_token(API_TOKEN);
    crate::app(state, None)
}

fn as_user(email: &str) -> Vec<(&'static str, String)> {
    vec![
        ("x-pipedash-proxy-secret", PROXY_SECRET.into()),
        ("x-forwarded-email", email.into()),
    ]
}

fn bearer() -> Vec<(&'static str, String)> {
    vec![("authorization", format!("Bearer {API_TOKEN}"))]
}

async fn call(
    app: &Router, method: Method, uri: &str, headers: &[(&'static str, String)],
) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    for (name, value) in headers {
        request = request.header(*name, value);
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::from("{}")).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();

    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

#[tokio::test]
async fn a_proxied_viewer_reads_without_a_bearer_token() {
    let host = crate::test_support::server("routes-viewer-read").await;
    let app = roles_on(&host.state);
    let uri = "/api/v1/pipelines/cached";

    let (status, body) = call(&app, Method::GET, uri, &as_user("Ana@x.vn")).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        call(&app, Method::GET, uri, &[]).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(&app, Method::GET, uri, &bearer()).await.0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn a_bad_proxy_secret_falls_back_to_the_bearer_token() {
    let host = crate::test_support::server("routes-bad-secret").await;
    let app = roles_on(&host.state);
    let uri = "/api/v1/providers/draft";
    let wrong = vec![
        ("x-pipedash-proxy-secret", "wrong".to_string()),
        ("x-forwarded-email", "ana@x.vn".to_string()),
    ];
    let missing = vec![("x-forwarded-email", "ana@x.vn".to_string())];

    for headers in [wrong.clone(), missing.clone()] {
        assert_eq!(
            call(&app, Method::POST, uri, &headers).await.0,
            StatusCode::UNAUTHORIZED,
            "{headers:?}"
        );
        let with_token = [headers.clone(), bearer()].concat();
        let (status, body) = call(&app, Method::POST, uri, &with_token).await;
        assert_ne!(status, StatusCode::UNAUTHORIZED, "{headers:?}");
        assert_ne!(body["code"], "ROLE_FORBIDDEN", "{headers:?}");
    }
}

#[tokio::test]
async fn roles_off_ignores_proxy_headers() {
    let host = crate::test_support::server("routes-roles-off").await;
    host.state.set_api_token(API_TOKEN);
    let app = crate::app(host.state.clone(), None);
    let empty_secret = vec![
        ("x-pipedash-proxy-secret", String::new()),
        ("x-forwarded-email", "boss@x.vn".to_string()),
    ];

    let (status, _) = call(&app, Method::GET, "/api/v1/pipelines/cached", &empty_secret).await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        call(&app, Method::GET, "/api/v1/me", &bearer()).await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn a_viewer_is_refused_changes_with_the_needed_role() {
    let host = crate::test_support::server("routes-viewer-forbidden").await;
    let app = roles_on(&host.state);
    let viewer_with_token = [as_user("ana@x.vn"), bearer()].concat();

    for headers in [as_user("ana@x.vn"), viewer_with_token] {
        let (status, body) = call(&app, Method::POST, "/api/v1/providers/draft", &headers).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(body["code"], "ROLE_FORBIDDEN");
        assert!(
            body["message"].as_str().unwrap().contains("admin"),
            "{body}"
        );
    }
    let (status, body) = call(
        &app,
        Method::POST,
        "/api/v1/pipelines/a/trigger",
        &as_user("ana@x.vn"),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], "ROLE_FORBIDDEN");
    assert!(
        body["message"].as_str().unwrap().contains("operator"),
        "{body}"
    );
}

#[tokio::test]
async fn an_operator_passes_operate_routes_only() {
    let host = crate::test_support::server("routes-operator").await;
    let core = host.state.core().await.unwrap();
    core.user_roles()
        .set_role("op@x.vn", "operator", "boss@x.vn")
        .await
        .unwrap();
    let app = roles_on(&host.state);

    let (_, trigger) = call(
        &app,
        Method::POST,
        "/api/v1/pipelines/a/trigger",
        &as_user("op@x.vn"),
    )
    .await;
    let (status, draft) = call(
        &app,
        Method::POST,
        "/api/v1/providers/draft",
        &as_user("op@x.vn"),
    )
    .await;

    assert_ne!(trigger["code"], "ROLE_FORBIDDEN", "{trigger}");
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(draft["code"], "ROLE_FORBIDDEN");
}

#[tokio::test]
async fn a_proxied_request_without_one_email_is_forbidden() {
    let host = crate::test_support::server("routes-bad-email").await;
    let app = roles_on(&host.state);
    let no_email = vec![("x-pipedash-proxy-secret", PROXY_SECRET.to_string())];

    for headers in [no_email, as_user("a@x.vn, b@x.vn"), as_user(" ")] {
        for uri in [
            "/api/v1/pipelines/cached",
            "/api/v1/ws",
            "/api/v1/vault/status",
        ] {
            assert_eq!(
                call(&app, Method::GET, uri, &headers).await.0,
                StatusCode::FORBIDDEN,
                "{uri} {headers:?}"
            );
        }
    }
}

#[tokio::test]
async fn a_failing_role_store_is_a_503() {
    let host = crate::test_support::server("routes-store-error").await;
    let app = roles_on(&host.state);
    let pipedash_core::infrastructure::database::DatabasePool::Sqlite(pool) = host
        .state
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

    let (status, _) = call(&app, Method::GET, "/api/v1/me", &as_user("ana@x.vn")).await;

    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn me_reports_the_role_and_what_it_can_do() {
    let host = crate::test_support::server("routes-me").await;
    let core = host.state.core().await.unwrap();
    core.user_roles()
        .set_role("op@x.vn", "operator", "boss@x.vn")
        .await
        .unwrap();
    let app = roles_on(&host.state);
    let cases = [
        ("Ana@x.vn", "ana@x.vn", "viewer", [false, false, false]),
        ("op@x.vn", "op@x.vn", "operator", [true, false, false]),
        ("BOSS@x.vn", "boss@x.vn", "admin", [true, true, true]),
    ];

    for (sent, email, role, [operate, configure, manage_users]) in cases {
        let (status, body) = call(&app, Method::GET, "/api/v1/me", &as_user(sent)).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body,
            json!({
                "email": email,
                "role": role,
                "can": {
                    "operate": operate,
                    "configure": configure,
                    "manage_users": manage_users,
                },
            })
        );
    }
    assert_eq!(
        call(&app, Method::GET, "/api/v1/me", &bearer()).await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn vault_status_needs_no_password_behind_the_proxy() {
    let host = crate::test_support::server("routes-vault-status").await;
    host.state.set_api_token(API_TOKEN);
    let roles_off = crate::app(host.state.clone(), None);
    let app = roles_on(&host.state);
    let uri = "/api/v1/vault/status";

    let (_, before) = call(&roles_off, Method::GET, uri, &[]).await;
    let (_, direct) = call(&app, Method::GET, uri, &[]).await;
    let (status, proxied) = call(&app, Method::GET, uri, &as_user("ana@x.vn")).await;

    assert_eq!(before["requires_password"], true, "{before}");
    assert_eq!(direct, before);
    assert_eq!(status, StatusCode::OK);
    let mut expected = before.clone();
    expected["requires_password"] = false.into();
    assert_eq!(proxied, expected);
}

#[tokio::test]
async fn a_plain_websocket_request_is_unchanged() {
    let host = crate::test_support::server("routes-ws-plain").await;
    host.state.set_api_token(API_TOKEN);
    let roles_off = crate::app(host.state.clone(), None);
    let app = roles_on(&host.state);

    let before = call(&roles_off, Method::GET, "/api/v1/ws", &[]).await.0;
    let after = call(&app, Method::GET, "/api/v1/ws", &[]).await.0;
    let viewer = call(&app, Method::GET, "/api/v1/ws", &as_user("ana@x.vn"))
        .await
        .0;

    assert_eq!(after, before);
    assert_eq!(viewer, before);
}
