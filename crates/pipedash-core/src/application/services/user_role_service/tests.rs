use std::collections::HashSet;

use super::{
    list_users,
    remove_user,
    set_user_role,
};
use crate::domain::DomainError;
use crate::infrastructure::database::{
    init_database,
    DatabasePool,
    UserRoleRepository,
};

async fn repository() -> (tempfile::TempDir, UserRoleRepository) {
    let dir = tempfile::tempdir().unwrap();
    let pool = init_database(dir.path().join("roles.db")).await.unwrap();

    (dir, UserRoleRepository::new(DatabasePool::Sqlite(pool)))
}

fn locked(emails: &[&str]) -> HashSet<String> {
    emails.iter().map(|email| (*email).to_string()).collect()
}

fn code(error: DomainError) -> &'static str {
    error.code()
}

#[tokio::test]
async fn list_merges_config_admins_as_locked_rows() {
    let (_dir, roles) = repository().await;
    roles.get_or_create_viewer("ana@x.io").await.unwrap();
    roles.get_or_create_viewer("boss@x.io").await.unwrap();
    let config = locked(&["boss@x.io", "root@x.io"]);

    let users = list_users(&roles, &config).await.unwrap();

    let summary: Vec<(&str, &str, bool)> = users
        .iter()
        .map(|user| (user.email.as_str(), user.role.as_str(), user.locked))
        .collect();
    assert_eq!(
        summary,
        [
            ("ana@x.io", "viewer", false),
            ("boss@x.io", "admin", true),
            ("root@x.io", "admin", true),
        ]
    );
    assert!(users[0].first_seen_at.is_some());
    assert!(users[2].first_seen_at.is_none());
}

#[tokio::test]
async fn set_role_normalizes_the_email_and_records_who() {
    let (_dir, roles) = repository().await;
    let config = locked(&["boss@x.io"]);

    let user = set_user_role(&roles, &config, "  Ana@X.io ", "operator", "boss@x.io")
        .await
        .unwrap();

    assert_eq!(user.email, "ana@x.io");
    assert_eq!(user.role, "operator");
    assert!(!user.locked);
    let row = roles.get("ana@x.io").await.unwrap().unwrap();
    assert_eq!(row.updated_by.as_deref(), Some("boss@x.io"));
}

#[tokio::test]
async fn config_admins_cannot_be_changed_or_removed() {
    let (_dir, roles) = repository().await;
    let config = locked(&["boss@x.io"]);

    for role in ["viewer", "admin"] {
        let error = set_user_role(&roles, &config, "BOSS@x.io", role, "boss@x.io")
            .await
            .unwrap_err();
        assert_eq!(code(error), "LOCKED_USER");
    }
    let error = remove_user(&roles, &config, "boss@x.io", "boss@x.io")
        .await
        .unwrap_err();
    assert_eq!(code(error), "LOCKED_USER");
    assert_eq!(roles.get("boss@x.io").await.unwrap(), None);
}

#[tokio::test]
async fn the_last_admin_cannot_be_demoted_or_removed() {
    let (_dir, roles) = repository().await;
    let none = HashSet::new();
    roles.set_role("ana@x.io", "admin", "seed").await.unwrap();

    let demote = set_user_role(&roles, &none, "ana@x.io", "operator", "ana@x.io")
        .await
        .unwrap_err();
    let remove = remove_user(&roles, &none, "ana@x.io", "ana@x.io")
        .await
        .unwrap_err();

    assert_eq!(code(demote), "LAST_ADMIN");
    assert_eq!(code(remove), "LAST_ADMIN");
    assert_eq!(roles.get("ana@x.io").await.unwrap().unwrap().role, "admin");
}

#[tokio::test]
async fn an_admin_may_step_down_when_another_admin_remains() {
    let (_dir, roles) = repository().await;
    let none = HashSet::new();
    roles.set_role("ana@x.io", "admin", "seed").await.unwrap();
    roles.set_role("bo@x.io", "admin", "seed").await.unwrap();

    let user = set_user_role(&roles, &none, "ana@x.io", "viewer", "ana@x.io")
        .await
        .unwrap();
    let last = remove_user(&roles, &none, "bo@x.io", "ana@x.io")
        .await
        .unwrap_err();

    assert_eq!(user.role, "viewer");
    assert_eq!(code(last), "LAST_ADMIN");
}

#[tokio::test]
async fn a_config_admin_keeps_the_last_db_admin_removable() {
    let (_dir, roles) = repository().await;
    let config = locked(&["boss@x.io"]);
    roles.set_role("ana@x.io", "admin", "seed").await.unwrap();

    set_user_role(&roles, &config, "ana@x.io", "viewer", "boss@x.io")
        .await
        .unwrap();
    remove_user(&roles, &config, "ana@x.io", "boss@x.io")
        .await
        .unwrap();

    assert_eq!(roles.get("ana@x.io").await.unwrap(), None);
}

#[tokio::test]
async fn concurrent_demotions_keep_one_admin() {
    let (_dir, roles) = repository().await;
    let none = HashSet::new();
    roles.set_role("ana@x.io", "admin", "seed").await.unwrap();
    roles.set_role("bo@x.io", "admin", "seed").await.unwrap();

    let (a, b) = tokio::join!(
        set_user_role(&roles, &none, "ana@x.io", "viewer", "bo@x.io"),
        remove_user(&roles, &none, "bo@x.io", "ana@x.io")
    );

    assert!(a.is_ok() != b.is_ok(), "{a:?} {b:?}");
    assert_eq!(roles.count_role("admin").await.unwrap(), 1);
}

#[tokio::test]
async fn bad_input_is_rejected() {
    let (_dir, roles) = repository().await;
    let none = HashSet::new();

    for role in ["Admin", "owner", ""] {
        let error = set_user_role(&roles, &none, "ana@x.io", role, "boss@x.io")
            .await
            .unwrap_err();
        assert_eq!(code(error), "INVALID_ROLE", "{role:?}");
    }
    for email in [
        "",
        "  ",
        "ana",
        "@x.io",
        "ana@",
        "a@b@c",
        "a b@x.io",
        "a@x.io,b@x.io",
    ] {
        let error = set_user_role(&roles, &none, email, "viewer", "boss@x.io")
            .await
            .unwrap_err();
        assert_eq!(code(error), "INVALID_EMAIL", "{email:?}");
        let error = remove_user(&roles, &none, email, "boss@x.io")
            .await
            .unwrap_err();
        assert_eq!(code(error), "INVALID_EMAIL", "{email:?}");
    }
    assert!(roles.list().await.unwrap().is_empty());
}

#[tokio::test]
async fn removing_an_unknown_user_is_not_found() {
    let (_dir, roles) = repository().await;

    let error = remove_user(&roles, &HashSet::new(), "ana@x.io", "boss@x.io")
        .await
        .unwrap_err();

    assert_eq!(code(error), "NOT_FOUND");
}
