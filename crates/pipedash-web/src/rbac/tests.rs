use axum::http::Method;

use super::rules::{
    allows,
    normalize_path,
    Role,
};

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
        (Method::POST, "/api/v1/pipelines/a/trigger", Role::Operator),
    ];

    for (method, path, role) in cases {
        assert_eq!(needed(method.clone(), path), Some(role), "{method} {path}");
    }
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
