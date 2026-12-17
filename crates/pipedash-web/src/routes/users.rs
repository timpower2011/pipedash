use std::collections::HashSet;

use axum::extract::{
    Path,
    State,
};
use axum::http::StatusCode;
use axum::routing::{
    delete,
    get,
    put,
};
use axum::{
    Extension,
    Json,
    Router,
};
use pipedash_core::application::services::user_role_service::{
    list_users,
    remove_user,
    set_user_role,
    UserView,
};
use pipedash_core::infrastructure::database::UserRoleRepository;
use serde::Deserialize;

use crate::error::{
    ApiResult,
    AppError,
};
use crate::rbac::resolve::CurrentUser;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct AddUserRequest {
    pub email: String,
    pub role: String,
}

#[derive(Deserialize)]
pub struct SetRoleRequest {
    pub role: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(add))
        .route("/{email}/role", put(set_role))
        .route("/{email}", delete(remove))
}

async fn admin(
    state: &AppState, user: Option<Extension<CurrentUser>>,
) -> ApiResult<(UserRoleRepository, &HashSet<String>, String)> {
    let (Some(config), Some(Extension(user))) = (state.rbac(), user) else {
        return Err(AppError::not_found("Roles are off for this request"));
    };

    Ok((
        state.core().await?.user_roles(),
        config.admin_emails(),
        user.email,
    ))
}

async fn list(
    State(state): State<AppState>, user: Option<Extension<CurrentUser>>,
) -> ApiResult<Json<Vec<UserView>>> {
    let (roles, locked, _) = admin(&state, user).await?;

    Ok(Json(list_users(&roles, locked).await?))
}

async fn add(
    State(state): State<AppState>, user: Option<Extension<CurrentUser>>,
    Json(body): Json<AddUserRequest>,
) -> ApiResult<Json<UserView>> {
    let (roles, locked, by) = admin(&state, user).await?;

    Ok(Json(
        set_user_role(&roles, locked, &body.email, &body.role, &by).await?,
    ))
}

async fn set_role(
    State(state): State<AppState>, user: Option<Extension<CurrentUser>>, Path(email): Path<String>,
    Json(body): Json<SetRoleRequest>,
) -> ApiResult<Json<UserView>> {
    let (roles, locked, by) = admin(&state, user).await?;

    Ok(Json(
        set_user_role(&roles, locked, &email, &body.role, &by).await?,
    ))
}

async fn remove(
    State(state): State<AppState>, user: Option<Extension<CurrentUser>>, Path(email): Path<String>,
) -> ApiResult<StatusCode> {
    let (roles, locked, by) = admin(&state, user).await?;
    remove_user(&roles, locked, &email, &by).await?;

    Ok(StatusCode::NO_CONTENT)
}
