use std::collections::{
    BTreeMap,
    HashSet,
};

use chrono::{
    DateTime,
    Utc,
};
use serde::Serialize;
use tokio::sync::Mutex;

use crate::domain::{
    DomainError,
    DomainResult,
};
use crate::infrastructure::database::{
    UserRole,
    UserRoleRepository,
};

const ADMIN: &str = "admin";

static ROLE_CHANGES: Mutex<()> = Mutex::const_new(());

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UserView {
    pub email: String,
    pub role: String,
    pub locked: bool,
    pub first_seen_at: Option<DateTime<Utc>>,
    pub last_seen_at: Option<DateTime<Utc>>,
}

fn view(row: UserRole, locked: &HashSet<String>) -> UserView {
    let is_locked = locked.contains(&row.email);

    UserView {
        role: if is_locked { ADMIN.into() } else { row.role },
        locked: is_locked,
        first_seen_at: Some(row.first_seen_at),
        last_seen_at: row.last_seen_at,
        email: row.email,
    }
}

fn config_admin(email: &str) -> UserView {
    UserView {
        email: email.into(),
        role: ADMIN.into(),
        locked: true,
        first_seen_at: None,
        last_seen_at: None,
    }
}

fn normalize_email(raw: &str) -> DomainResult<String> {
    let email = raw.trim().to_lowercase();
    let well_formed = email
        .split_once('@')
        .is_some_and(|(local, domain)| !local.is_empty() && !domain.is_empty())
        && email.matches('@').count() == 1
        && !email.contains(|c: char| c.is_whitespace() || c.is_control() || c == ',');
    if well_formed {
        return Ok(email);
    }

    Err(DomainError::BadRequest {
        code: "INVALID_EMAIL",
        message: format!("Not a valid email address: {raw:?}"),
    })
}

async fn check_change(
    roles: &UserRoleRepository, locked: &HashSet<String>, email: &str, demotes: bool,
) -> DomainResult<()> {
    if locked.contains(email) {
        return Err(DomainError::Conflict {
            code: "LOCKED_USER",
            message: format!(
                "{email} is an admin from PIPEDASH_ADMIN_EMAILS and can't be changed."
            ),
        });
    }
    if !demotes || !locked.is_empty() {
        return Ok(());
    }
    let is_admin = roles.get(email).await?.is_some_and(|row| row.role == ADMIN);
    if is_admin && roles.count_role(ADMIN).await? <= 1 {
        return Err(DomainError::Conflict {
            code: "LAST_ADMIN",
            message: format!("{email} is the last admin."),
        });
    }

    Ok(())
}

pub async fn list_users(
    roles: &UserRoleRepository, locked: &HashSet<String>,
) -> DomainResult<Vec<UserView>> {
    let mut users: BTreeMap<String, UserView> = roles
        .list()
        .await?
        .into_iter()
        .map(|row| (row.email.clone(), view(row, locked)))
        .collect();
    for email in locked {
        users
            .entry(email.clone())
            .or_insert_with(|| config_admin(email));
    }

    Ok(users.into_values().collect())
}

pub async fn set_user_role(
    roles: &UserRoleRepository, locked: &HashSet<String>, email: &str, role: &str, by: &str,
) -> DomainResult<UserView> {
    let email = normalize_email(email)?;
    let _changes = ROLE_CHANGES.lock().await;
    check_change(roles, locked, &email, role != ADMIN).await?;
    roles.set_role(&email, role, by).await?;
    tracing::info!(by, email = %email, role, "user role changed");
    let row = roles
        .get(&email)
        .await?
        .ok_or_else(|| DomainError::NotFound(format!("User not found: {email}")))?;

    Ok(view(row, locked))
}

pub async fn remove_user(
    roles: &UserRoleRepository, locked: &HashSet<String>, email: &str, by: &str,
) -> DomainResult<()> {
    let email = normalize_email(email)?;
    let _changes = ROLE_CHANGES.lock().await;
    check_change(roles, locked, &email, true).await?;
    if !roles.delete(&email).await? {
        return Err(DomainError::NotFound(format!("User not found: {email}")));
    }
    tracing::info!(by, email = %email, role = "removed", "user role changed");

    Ok(())
}

#[cfg(test)]
mod tests;
