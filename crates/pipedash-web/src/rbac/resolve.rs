use std::collections::HashSet;

use axum::extract::{
    Request,
    State,
};
use axum::http::{
    HeaderMap,
    HeaderName,
    StatusCode,
};
use axum::middleware::Next;
use axum::response::{
    IntoResponse,
    Response,
};

use super::rules::{
    allows,
    Role,
};
use crate::error::{
    ApiError,
    AppError,
};
use crate::state::AppState;

const SECRET_HEADER: &str = "x-pipedash-proxy-secret";
const DEFAULT_EMAIL_HEADER: &str = "x-forwarded-email";

#[derive(Debug)]
pub struct RbacConfig {
    proxy_secret: String,
    email_header: HeaderName,
    admin_emails: HashSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentUser {
    pub email: String,
    pub role: Role,
    pub locked: bool,
}

fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

impl RbacConfig {
    pub fn from_env() -> Option<Self> {
        let var = |name| std::env::var(name).ok();
        Self::parse(
            &var("PIPEDASH_PROXY_SECRET").unwrap_or_default(),
            var("PIPEDASH_TRUSTED_EMAIL_HEADER").as_deref(),
            &var("PIPEDASH_ADMIN_EMAILS").unwrap_or_default(),
        )
    }

    pub(crate) fn parse(
        secret: &str, email_header: Option<&str>, admin_emails: &str,
    ) -> Option<Self> {
        let proxy_secret = secret.trim();
        if proxy_secret.is_empty() {
            return None;
        }
        let header = email_header
            .map(str::trim)
            .filter(|header| !header.is_empty())
            .unwrap_or(DEFAULT_EMAIL_HEADER);
        let email_header = HeaderName::try_from(header)
            .inspect_err(|error| {
                tracing::error!(%error, header, "Roles are off: the trusted email header name is invalid");
            })
            .ok()?;
        let admin_emails = admin_emails
            .split(',')
            .map(normalize_email)
            .filter(|email| !email.is_empty())
            .collect();

        Some(Self {
            proxy_secret: proxy_secret.to_string(),
            email_header,
            admin_emails,
        })
    }

    fn proxied(&self, headers: &HeaderMap) -> bool {
        headers
            .get(SECRET_HEADER)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| crate::token_matches(value, &self.proxy_secret))
    }

    fn email(&self, headers: &HeaderMap) -> Option<String> {
        let mut values = headers.get_all(&self.email_header).iter();
        let (Some(value), None) = (values.next(), values.next()) else {
            return None;
        };
        let email = normalize_email(value.to_str().ok()?);

        (!email.is_empty() && !email.contains(',')).then_some(email)
    }
}

async fn stored_role(state: &AppState, email: &str) -> Result<Role, String> {
    let core = state.core().await.map_err(|error| error.error.message)?;
    let roles = core.user_roles();
    let row = roles
        .get_or_create_viewer(email)
        .await
        .map_err(|error| error.to_string())?;
    roles
        .touch(email)
        .await
        .map_err(|error| error.to_string())?;

    row.role.parse()
}

pub async fn resolve(
    state: &AppState, headers: &HeaderMap,
) -> Result<Option<CurrentUser>, StatusCode> {
    let Some(config) = state.rbac() else {
        return Ok(None);
    };
    if !config.proxied(headers) {
        return Ok(None);
    }
    let email = config.email(headers).ok_or(StatusCode::FORBIDDEN)?;
    if config.admin_emails.contains(&email) {
        return Ok(Some(CurrentUser {
            email,
            role: Role::Admin,
            locked: true,
        }));
    }
    let role = stored_role(state, &email).await.map_err(|error| {
        tracing::warn!(%error, "Failed to resolve the user's role");
        StatusCode::SERVICE_UNAVAILABLE
    })?;

    Ok(Some(CurrentUser {
        email,
        role,
        locked: false,
    }))
}

pub async fn enforce(State(state): State<AppState>, mut req: Request, next: Next) -> Response {
    if !req.uri().path().starts_with("/api/v1/") {
        return next.run(req).await;
    }
    let user = match resolve(&state, req.headers()).await {
        Ok(Some(user)) => user,
        Ok(None) => return next.run(req).await,
        Err(status) => return status.into_response(),
    };
    if let Err(needed) = allows(user.role, req.method(), req.uri().path()) {
        return AppError::new(
            StatusCode::FORBIDDEN,
            ApiError::new("ROLE_FORBIDDEN", format!("This needs the {needed} role.")),
        )
        .into_response();
    }
    req.extensions_mut().insert(user);

    next.run(req).await
}
