use axum::{
    Extension,
    Json,
};
use serde::Serialize;

use crate::error::{
    ApiResult,
    AppError,
};
use crate::rbac::resolve::CurrentUser;
use crate::rbac::rules::{
    Permissions,
    Role,
};

#[derive(Debug, Serialize)]
pub struct MeResponse {
    pub email: String,
    pub role: Role,
    pub can: Permissions,
}

pub async fn current_user(user: Option<Extension<CurrentUser>>) -> ApiResult<Json<MeResponse>> {
    let Some(Extension(user)) = user else {
        return Err(AppError::not_found("Roles are off for this request"));
    };

    Ok(Json(MeResponse {
        can: user.role.permissions(),
        email: user.email,
        role: user.role,
    }))
}
