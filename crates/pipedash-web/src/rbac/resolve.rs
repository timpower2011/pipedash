use std::collections::HashSet;
use std::env::VarError;
use std::fmt;

use anyhow::Context;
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

pub struct RbacConfig {
    proxy_secret: String,
    email_header: HeaderName,
    admin_emails: HashSet<String>,
}

impl fmt::Debug for RbacConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RbacConfig")
            .field("proxy_secret", &"<redacted>")
            .field("email_header", &self.email_header)
            .field("admin_emails", &self.admin_emails)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentUser {
    pub email: String,
    pub role: Role,
    pub locked: bool,
}

fn present(value: Result<String, VarError>, name: &str) -> anyhow::Result<Option<String>> {
    match value {
        Ok(value) => Ok(Some(value)),
        Err(VarError::NotPresent) => Ok(None),
        Err(VarError::NotUnicode(_)) => anyhow::bail!("{name} is not valid UTF-8"),
    }
}

fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

impl RbacConfig {
    pub fn from_env() -> anyhow::Result<Option<Self>> {
        Self::from_vars(
            std::env::var("PIPEDASH_PROXY_SECRET"),
            std::env::var("PIPEDASH_TRUSTED_EMAIL_HEADER"),
            std::env::var("PIPEDASH_ADMIN_EMAILS"),
        )
    }

    pub(crate) fn from_vars(
        secret: Result<String, VarError>, email_header: Result<String, VarError>,
        admin_emails: Result<String, VarError>,
    ) -> anyhow::Result<Option<Self>> {
        let secret = present(secret, "PIPEDASH_PROXY_SECRET")?;
        let email_header = present(email_header, "PIPEDASH_TRUSTED_EMAIL_HEADER")?;
        let admin_emails = present(admin_emails, "PIPEDASH_ADMIN_EMAILS")?;

        Self::parse(
            secret.as_deref().unwrap_or_default(),
            email_header.as_deref(),
            admin_emails.as_deref().unwrap_or_default(),
        )
    }

    pub(crate) fn parse(
        secret: &str, email_header: Option<&str>, admin_emails: &str,
    ) -> anyhow::Result<Option<Self>> {
        let header = email_header
            .map(str::trim)
            .filter(|header| !header.is_empty())
            .unwrap_or(DEFAULT_EMAIL_HEADER);
        let email_header = HeaderName::try_from(header).with_context(|| {
            format!("PIPEDASH_TRUSTED_EMAIL_HEADER is not a valid header name: {header:?}")
        })?;
        let proxy_secret = secret.trim();
        if proxy_secret.is_empty() {
            return Ok(None);
        }
        let admin_emails = admin_emails
            .split(',')
            .map(normalize_email)
            .filter(|email| !email.is_empty())
            .collect();

        Ok(Some(Self {
            proxy_secret: proxy_secret.to_string(),
            email_header,
            admin_emails,
        }))
    }

    pub fn admin_emails(&self) -> &HashSet<String> {
        &self.admin_emails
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

pub fn api_token(
    rbac: Option<&RbacConfig>, value: Result<String, VarError>,
) -> anyhow::Result<Option<String>> {
    if rbac.is_none() {
        return Ok(value.ok());
    }
    let token = present(value, "PIPEDASH_VAULT_PASSWORD")?;
    if token
        .as_deref()
        .is_some_and(|token| token.trim().is_empty())
    {
        anyhow::bail!("PIPEDASH_VAULT_PASSWORD is empty, which is not allowed when roles are on");
    }

    Ok(token)
}

async fn stored_role(state: &AppState, email: &str) -> Result<Role, String> {
    let core = state.core().await.map_err(|error| error.error.message)?;
    let row = core
        .user_roles()
        .seen(email)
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
        Err(StatusCode::FORBIDDEN) => {
            return AppError::new(
                StatusCode::FORBIDDEN,
                ApiError::new(
                    "NO_USABLE_EMAIL",
                    "The sign-in proxy did not send exactly one email address for you.",
                ),
            )
            .into_response()
        }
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
