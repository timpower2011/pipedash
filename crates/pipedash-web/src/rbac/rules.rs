use std::fmt;
use std::str::FromStr;

use axum::http::Method;
use serde::{
    Deserialize,
    Serialize,
};

const API_PREFIX: &str = "/api/v1/";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Viewer,
    Operator,
    Admin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Permissions {
    pub operate: bool,
    pub configure: bool,
    pub manage_users: bool,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Viewer => "viewer",
            Role::Operator => "operator",
            Role::Admin => "admin",
        }
    }

    pub fn permissions(self) -> Permissions {
        Permissions {
            operate: self >= Role::Operator,
            configure: self == Role::Admin,
            manage_users: self == Role::Admin,
        }
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Role {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "viewer" => Ok(Role::Viewer),
            "operator" => Ok(Role::Operator),
            "admin" => Ok(Role::Admin),
            other => Err(format!("unknown role: {other}")),
        }
    }
}

pub(crate) fn is_read(method: &Method) -> bool {
    matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
}

pub(crate) fn read_blocked(route: &str) -> bool {
    route.starts_with("storage/")
        || route == "providers/export"
        || (route.starts_with("push/") && route != "push/relay")
}

pub(crate) fn post_allowed(route: &str) -> bool {
    route == "vault/unlock"
        || route == "refresh/all"
        || route == "metrics/dashboard"
        || route == "devices/pairing"
        || (route.starts_with("providers/") && route.ends_with("/refresh"))
        || (route.starts_with("pipelines/")
            && (route.ends_with("/search")
                || route.ends_with("/download-ticket")
                || route.ends_with("/runs/query")))
}

pub fn normalize_path(path: &str) -> Option<String> {
    let decoded = urlencoding::decode(path).ok()?;
    let trimmed = decoded.strip_suffix('/').unwrap_or(&decoded);
    let mut segments = trimmed.split('/');
    segments.next();
    segments
        .all(|segment| !segment.is_empty() && !segment.contains(".."))
        .then(|| trimmed.to_string())
}

fn is_operate(route: &str) -> bool {
    let segments: Vec<&str> = route.split('/').collect();
    matches!(
        segments.as_slice(),
        ["pipelines", "cancel-runs" | "cancellation-targets"]
            | ["pipelines", _, "trigger" | "enable"]
            | ["pipelines", _, "trigger", "prepare"]
            | [
                "pipelines",
                _,
                "runs",
                _,
                "cancel" | "force-cancel" | "review" | "rerun" | "rerun-failed-jobs"
            ]
            | ["pipelines", _, "runs", _, "jobs", _, "rerun"]
    )
}

fn is_viewer_read(route: &str) -> bool {
    let provider_detail = route
        .strip_prefix("providers/")
        .is_some_and(|rest| !rest.contains('/'));
    !(read_blocked(route) || provider_detail || route == "users" || route.starts_with("users/"))
}

fn is_viewer_post(route: &str) -> bool {
    route == "notifications/center"
        || (post_allowed(route)
            && route != "devices/pairing"
            && !(route.starts_with("providers/") && route.split('/').count() != 3))
}

fn required_role(method: &Method, route: &str) -> Role {
    if is_read(method) {
        return if is_viewer_read(route) {
            Role::Viewer
        } else {
            Role::Admin
        };
    }
    if *method != Method::POST {
        return Role::Admin;
    }
    if is_viewer_post(route) {
        Role::Viewer
    } else if is_operate(route) {
        Role::Operator
    } else {
        Role::Admin
    }
}

pub fn allows(role: Role, method: &Method, path: &str) -> Result<(), Role> {
    let needed = match normalize_path(path) {
        None => Role::Admin,
        Some(normalized) => match normalized.strip_prefix(API_PREFIX) {
            Some(route) => required_role(method, route),
            None => return Ok(()),
        },
    };

    if role >= needed {
        Ok(())
    } else {
        Err(needed)
    }
}
