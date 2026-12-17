use chrono::{
    DateTime,
    Duration,
    Utc,
};

use super::bind::{
    delete_by_key,
    execute_bound,
    fetch_all_as,
    fetch_optional_as,
    BindValue,
};
use super::DatabasePool;
use crate::domain::{
    DomainError,
    DomainResult,
};

const ROLES: [&str; 3] = ["viewer", "operator", "admin"];
const TOUCH_INTERVAL_SECONDS: i64 = 60;
const COLUMNS: &str = "email, role, first_seen_at, last_seen_at, updated_by";

type Row = (
    String,
    String,
    DateTime<Utc>,
    Option<DateTime<Utc>>,
    Option<String>,
);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserRole {
    pub email: String,
    pub role: String,
    pub first_seen_at: DateTime<Utc>,
    pub last_seen_at: Option<DateTime<Utc>>,
    pub updated_by: Option<String>,
}

fn user_role(row: Row) -> UserRole {
    let (email, role, first_seen_at, last_seen_at, updated_by) = row;

    UserRole {
        email,
        role,
        first_seen_at,
        last_seen_at,
        updated_by,
    }
}

fn check_role(role: &str) -> DomainResult<()> {
    if ROLES.contains(&role) {
        return Ok(());
    }

    Err(DomainError::BadRequest {
        code: "INVALID_ROLE",
        message: format!("Unknown role: {role}"),
    })
}

pub struct UserRoleRepository {
    pool: DatabasePool,
}

impl UserRoleRepository {
    pub fn new(pool: DatabasePool) -> Self {
        Self { pool }
    }

    pub async fn get(&self, email: &str) -> DomainResult<Option<UserRole>> {
        let sql = format!(
            "SELECT {COLUMNS} FROM user_roles WHERE email = {}",
            self.pool.placeholder(1)
        );
        let row: Option<Row> =
            fetch_optional_as(&self.pool, &sql, &[BindValue::Text(email)]).await?;

        Ok(row.map(user_role))
    }

    pub async fn get_or_create_viewer(&self, email: &str) -> DomainResult<UserRole> {
        let sql = format!(
            "INSERT INTO user_roles (email, role, first_seen_at, updated_at) VALUES ({}) \
             ON CONFLICT (email) DO NOTHING",
            self.pool.placeholders(4)
        );
        let now = Utc::now();
        let values = [
            BindValue::Text(email),
            BindValue::Text("viewer"),
            BindValue::Timestamp(now),
            BindValue::Timestamp(now),
        ];
        execute_bound(&self.pool, &sql, &values).await?;

        self.get(email)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("User role not found: {email}")))
    }

    pub async fn touch(&self, email: &str) -> DomainResult<()> {
        let sql = format!(
            "UPDATE user_roles SET last_seen_at = {} \
             WHERE email = {} AND (last_seen_at IS NULL OR last_seen_at < {})",
            self.pool.placeholder(1),
            self.pool.placeholder(2),
            self.pool.placeholder(3)
        );
        let now = Utc::now();
        let values = [
            BindValue::Timestamp(now),
            BindValue::Text(email),
            BindValue::Timestamp(now - Duration::seconds(TOUCH_INTERVAL_SECONDS)),
        ];
        execute_bound(&self.pool, &sql, &values).await?;

        Ok(())
    }

    pub async fn list(&self) -> DomainResult<Vec<UserRole>> {
        let sql = format!("SELECT {COLUMNS} FROM user_roles ORDER BY email");
        let rows: Vec<Row> = fetch_all_as(&self.pool, &sql, &[]).await?;

        Ok(rows.into_iter().map(user_role).collect())
    }

    pub async fn set_role(&self, email: &str, role: &str, by: &str) -> DomainResult<()> {
        check_role(role)?;
        let sql = format!(
            "INSERT INTO user_roles (email, role, first_seen_at, updated_by, updated_at) \
             VALUES ({}) ON CONFLICT (email) DO UPDATE SET role = excluded.role, \
             updated_by = excluded.updated_by, updated_at = excluded.updated_at",
            self.pool.placeholders(5)
        );
        let now = Utc::now();
        let values = [
            BindValue::Text(email),
            BindValue::Text(role),
            BindValue::Timestamp(now),
            BindValue::Text(by),
            BindValue::Timestamp(now),
        ];
        execute_bound(&self.pool, &sql, &values).await?;

        Ok(())
    }

    pub async fn delete(&self, email: &str) -> DomainResult<bool> {
        delete_by_key(&self.pool, "user_roles", "email", email).await
    }

    pub async fn count_role(&self, role: &str) -> DomainResult<usize> {
        let sql = format!(
            "SELECT COUNT(*) FROM user_roles WHERE role = {}",
            self.pool.placeholder(1)
        );
        let row: Option<(i64,)> =
            fetch_optional_as(&self.pool, &sql, &[BindValue::Text(role)]).await?;

        Ok(row.map_or(0, |(count,)| usize::try_from(count).unwrap_or(0)))
    }
}

#[cfg(test)]
mod tests;
