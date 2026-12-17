use super::UserRoleRepository;
use crate::infrastructure::database::{
    init_database,
    DatabasePool,
};

async fn repository() -> (tempfile::TempDir, UserRoleRepository) {
    let dir = tempfile::tempdir().unwrap();
    let pool = init_database(dir.path().join("roles.db")).await.unwrap();

    (dir, UserRoleRepository::new(DatabasePool::Sqlite(pool)))
}

#[tokio::test]
async fn first_sight_creates_one_viewer_row() {
    let (_dir, repository) = repository().await;

    assert_eq!(repository.get("a@x.io").await.unwrap(), None);
    let first = repository.get_or_create_viewer("a@x.io").await.unwrap();
    let second = repository.get_or_create_viewer("a@x.io").await.unwrap();

    assert_eq!(first.role, "viewer");
    assert_eq!(first, second);
    assert_eq!(repository.list().await.unwrap().len(), 1);
}

#[tokio::test]
async fn concurrent_first_requests_create_one_row() {
    let (_dir, repository) = repository().await;

    let (a, b) = tokio::join!(
        repository.get_or_create_viewer("a@x.io"),
        repository.get_or_create_viewer("a@x.io")
    );

    assert_eq!(a.unwrap().email, b.unwrap().email);
    assert_eq!(repository.list().await.unwrap().len(), 1);
}

#[tokio::test]
async fn set_role_inserts_updates_and_counts() {
    let (_dir, repository) = repository().await;

    repository
        .set_role("a@x.io", "operator", "boss@x.io")
        .await
        .unwrap();
    let row = repository.get("a@x.io").await.unwrap().unwrap();
    assert_eq!(row.role, "operator");
    assert_eq!(row.updated_by.as_deref(), Some("boss@x.io"));

    repository
        .set_role("a@x.io", "admin", "boss@x.io")
        .await
        .unwrap();
    assert_eq!(
        repository.get("a@x.io").await.unwrap().unwrap().role,
        "admin"
    );
    assert_eq!(repository.count_role("admin").await.unwrap(), 1);
    assert_eq!(repository.count_role("viewer").await.unwrap(), 0);
}

#[tokio::test]
async fn invalid_role_is_rejected() {
    let (_dir, repository) = repository().await;

    assert!(repository
        .set_role("a@x.io", "root", "b@x.io")
        .await
        .is_err());
    assert_eq!(repository.get("a@x.io").await.unwrap(), None);
}

#[tokio::test]
async fn delete_reports_whether_a_row_existed() {
    let (_dir, repository) = repository().await;
    repository.get_or_create_viewer("a@x.io").await.unwrap();

    assert!(repository.delete("a@x.io").await.unwrap());
    assert!(!repository.delete("a@x.io").await.unwrap());
}

#[tokio::test]
async fn touch_writes_at_most_once_a_minute() {
    let (_dir, repository) = repository().await;
    repository.get_or_create_viewer("a@x.io").await.unwrap();
    assert_eq!(
        repository
            .get("a@x.io")
            .await
            .unwrap()
            .unwrap()
            .last_seen_at,
        None
    );

    repository.touch("a@x.io").await.unwrap();
    let first = repository
        .get("a@x.io")
        .await
        .unwrap()
        .unwrap()
        .last_seen_at;
    assert!(first.is_some());

    repository.touch("a@x.io").await.unwrap();
    let second = repository
        .get("a@x.io")
        .await
        .unwrap()
        .unwrap()
        .last_seen_at;
    assert_eq!(first, second);
}

#[tokio::test]
async fn touch_writes_again_after_a_minute() {
    let dir = tempfile::tempdir().unwrap();
    let pool = init_database(dir.path().join("roles.db")).await.unwrap();
    let repository = UserRoleRepository::new(DatabasePool::Sqlite(pool.clone()));
    repository.get_or_create_viewer("a@x.io").await.unwrap();
    let old = chrono::Utc::now() - chrono::Duration::minutes(2);
    sqlx::query("UPDATE user_roles SET last_seen_at = ? WHERE email = ?")
        .bind(old)
        .bind("a@x.io")
        .execute(&pool)
        .await
        .unwrap();

    repository.touch("a@x.io").await.unwrap();

    let seen = repository
        .get("a@x.io")
        .await
        .unwrap()
        .unwrap()
        .last_seen_at;
    assert!(
        seen.unwrap() > old + chrono::Duration::minutes(1),
        "{seen:?}"
    );
}

async fn pooled() -> (tempfile::TempDir, sqlx::SqlitePool, UserRoleRepository) {
    let dir = tempfile::tempdir().unwrap();
    let pool = init_database(dir.path().join("roles.db")).await.unwrap();
    let repository = UserRoleRepository::new(DatabasePool::Sqlite(pool.clone()));

    (dir, pool, repository)
}

const INSERT: &str = "CREATE TRIGGER refuse_insert BEFORE INSERT ON user_roles \
                      BEGIN SELECT RAISE(ABORT, 'refused'); END";
const UPDATE: &str = "CREATE TRIGGER refuse_update BEFORE UPDATE ON user_roles \
                      BEGIN SELECT RAISE(ABORT, 'refused'); END";

async fn refuse(pool: &sqlx::SqlitePool, trigger: &'static str) {
    sqlx::query(trigger).execute(pool).await.unwrap();
}

async fn last_seen(pool: &sqlx::SqlitePool, email: &str, at: chrono::DateTime<chrono::Utc>) {
    sqlx::query("UPDATE user_roles SET last_seen_at = ? WHERE email = ?")
        .bind(at)
        .bind(email)
        .execute(pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn seeing_a_new_user_stores_a_viewer_and_the_visit() {
    let (_dir, _pool, repository) = pooled().await;

    let seen = repository.seen("a@x.io").await.unwrap();

    assert_eq!(seen.role, "viewer");
    let row = repository.get("a@x.io").await.unwrap().unwrap();
    assert!(row.last_seen_at.is_some());
}

#[tokio::test]
async fn seeing_a_recent_user_writes_nothing() {
    let (_dir, pool, repository) = pooled().await;
    repository.seen("a@x.io").await.unwrap();
    let before = repository.get("a@x.io").await.unwrap().unwrap();
    refuse(&pool, INSERT).await;
    refuse(&pool, UPDATE).await;

    let seen = repository.seen("a@x.io").await.unwrap();

    assert_eq!(seen, before);
    assert_eq!(repository.get("a@x.io").await.unwrap().unwrap(), before);
}

#[tokio::test]
async fn seeing_a_stale_user_records_the_visit() {
    let (_dir, pool, repository) = pooled().await;
    repository.seen("a@x.io").await.unwrap();
    let old = chrono::Utc::now() - chrono::Duration::minutes(2);
    last_seen(&pool, "a@x.io", old).await;
    refuse(&pool, INSERT).await;

    repository.seen("a@x.io").await.unwrap();

    let row = repository.get("a@x.io").await.unwrap().unwrap();
    assert!(row.last_seen_at.unwrap() > old + chrono::Duration::minutes(1));
}

#[tokio::test]
async fn a_failed_visit_record_still_returns_the_role() {
    let (_dir, pool, repository) = pooled().await;
    repository
        .set_role("a@x.io", "operator", "boss@x.io")
        .await
        .unwrap();
    refuse(&pool, UPDATE).await;

    let seen = repository.seen("a@x.io").await.unwrap();

    assert_eq!(seen.role, "operator");
    assert_eq!(
        repository
            .get("a@x.io")
            .await
            .unwrap()
            .unwrap()
            .last_seen_at,
        None
    );
}

#[tokio::test]
async fn a_failed_first_insert_is_an_error() {
    let (_dir, pool, repository) = pooled().await;
    refuse(&pool, INSERT).await;

    assert!(repository.seen("a@x.io").await.is_err());
}
