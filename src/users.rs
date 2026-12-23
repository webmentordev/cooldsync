use argon2::{
    Argon2,
    password_hash::{PasswordHasher, SaltString, rand_core::OsRng},
};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    AppState, activity,
    error::ApiError,
    extract::{AdminUser, AuthUser},
};

#[derive(Serialize, sqlx::FromRow)]
pub struct UserInfo {
    pub id: String,
    pub email: String,
    pub username: String,
    pub role: String,
    pub is_super_admin: bool,
}

#[derive(Deserialize)]
pub struct CreateUser {
    email: String,
    username: String,
    password: String,
}

#[derive(Deserialize)]
pub struct UpdateRole {
    role: String,
}

fn hash_password(password: &str) -> Result<String, ApiError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| ApiError::Internal)
}

pub async fn me(State(state): State<AppState>, user: AuthUser) -> Result<Json<UserInfo>, ApiError> {
    let me =
        sqlx::query_as("SELECT id, email, username, role, is_super_admin FROM users WHERE id = ?")
            .bind(&user.id)
            .fetch_one(&state.pool)
            .await?;
    Ok(Json(me))
}

pub async fn list(
    State(state): State<AppState>,
    _user: AuthUser,
) -> Result<Json<Vec<UserInfo>>, ApiError> {
    let users = sqlx::query_as(
        "SELECT id, email, username, role, is_super_admin FROM users ORDER BY username",
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(users))
}

pub async fn create(
    State(state): State<AppState>,
    admin: AdminUser,
    Json(req): Json<CreateUser>,
) -> Result<(StatusCode, Json<UserInfo>), ApiError> {
    let email = req.email.trim().to_lowercase();
    let username = req.username.trim().to_string();

    if !email.contains('@') {
        return Err(ApiError::BadRequest("Invalid email"));
    }
    if username.is_empty() || username.contains(char::is_whitespace) || username.contains('@') {
        return Err(ApiError::BadRequest("Invalid username"));
    }
    if req.password.len() < 8 {
        return Err(ApiError::BadRequest(
            "Password must be at least 8 characters",
        ));
    }

    let password = req.password;
    let hash = tokio::task::spawn_blocking(move || hash_password(&password))
        .await
        .map_err(|_| ApiError::Internal)??;

    let created: UserInfo = sqlx::query_as(
        "INSERT INTO users (id, email, username, password_hash, role)
         VALUES (?, ?, ?, ?, 'user')
         RETURNING id, email, username, role, is_super_admin",
    )
    .bind(Uuid::now_v7().to_string())
    .bind(&email)
    .bind(&username)
    .bind(&hash)
    .fetch_one(&state.pool)
    .await?;

    activity::record(
        &state.pool,
        Some(&admin.id),
        &admin.username,
        "user.create",
        Some(&created.username),
        None,
    )
    .await;

    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_role(
    State(state): State<AppState>,
    admin: AdminUser,
    Path(id): Path<String>,
    Json(req): Json<UpdateRole>,
) -> Result<Json<UserInfo>, ApiError> {
    if req.role != "admin" && req.role != "user" {
        return Err(ApiError::BadRequest("Invalid role"));
    }

    let actor_is_super_admin: Option<bool> =
        sqlx::query_scalar("SELECT is_super_admin FROM users WHERE id = ?")
            .bind(&admin.id)
            .fetch_optional(&state.pool)
            .await?;

    if actor_is_super_admin != Some(true) {
        return Err(ApiError::BadRequest(
            "Only the super admin can change roles",
        ));
    }

    let is_super_admin: Option<bool> =
        sqlx::query_scalar("SELECT is_super_admin FROM users WHERE id = ?")
            .bind(&id)
            .fetch_optional(&state.pool)
            .await?;

    match is_super_admin {
        None => return Err(ApiError::BadRequest("User not found")),
        Some(true) => return Err(ApiError::BadRequest("The super admin cannot be changed")),
        Some(false) => {}
    }

    let updated: UserInfo = sqlx::query_as(
        "UPDATE users SET role = ? WHERE id = ? AND is_super_admin = 0
         RETURNING id, email, username, role, is_super_admin",
    )
    .bind(&req.role)
    .bind(&id)
    .fetch_one(&state.pool)
    .await?;

    let action = if updated.role == "admin" {
        "user.promote"
    } else {
        "user.demote"
    };

    activity::record(
        &state.pool,
        Some(&admin.id),
        &admin.username,
        action,
        Some(&updated.username),
        None,
    )
    .await;

    Ok(Json(updated))
}
