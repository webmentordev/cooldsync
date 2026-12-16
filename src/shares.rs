use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Deserialize;
use sqlx::AssertSqlSafe;

use crate::{AppState, activity, error::ApiError, extract::AuthUser, users::UserInfo};

#[derive(Deserialize)]
pub struct AddShare {
    user_id: String,
}

fn tables(kind: &str) -> Result<(&'static str, &'static str, &'static str), ApiError> {
    match kind {
        "folder" => Ok(("folders", "folder_shares", "folder_id")),
        "file" => Ok(("files", "file_shares", "file_id")),
        _ => Err(ApiError::NotFound),
    }
}

async fn require_owner(
    state: &AppState,
    table: &str,
    user_id: &str,
    id: &str,
) -> Result<String, ApiError> {
    let sql = format!("SELECT name FROM {table} WHERE id = ? AND owner_id = ?");
    let name: Option<String> = sqlx::query_scalar(AssertSqlSafe(sql))
        .bind(id)
        .bind(user_id)
        .fetch_optional(&state.pool)
        .await?;
    name.ok_or(ApiError::NotFound)
}

pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
    Path((kind, id)): Path<(String, String)>,
) -> Result<Json<Vec<UserInfo>>, ApiError> {
    let (table, share_table, col) = tables(&kind)?;
    require_owner(&state, table, &user.id, &id).await?;

    let sql = format!(
        "SELECT u.id, u.email, u.username, u.role
         FROM {share_table} sh JOIN users u ON u.id = sh.user_id
         WHERE sh.{col} = ? ORDER BY u.username"
    );
    let users = sqlx::query_as::<_, UserInfo>(AssertSqlSafe(sql))
        .bind(&id)
        .fetch_all(&state.pool)
        .await?;

    Ok(Json(users))
}

pub async fn add(
    State(state): State<AppState>,
    user: AuthUser,
    Path((kind, id)): Path<(String, String)>,
    Json(req): Json<AddShare>,
) -> Result<StatusCode, ApiError> {
    let (table, share_table, col) = tables(&kind)?;
    let name = require_owner(&state, table, &user.id, &id).await?;

    if req.user_id == user.id {
        return Err(ApiError::BadRequest("Cannot share with yourself"));
    }

    let target: Option<String> = sqlx::query_scalar("SELECT username FROM users WHERE id = ?")
        .bind(&req.user_id)
        .fetch_optional(&state.pool)
        .await?;
    let target = target.ok_or(ApiError::BadRequest("User not found"))?;

    let sql = format!("INSERT OR IGNORE INTO {share_table} ({col}, user_id) VALUES (?, ?)");
    let result = sqlx::query(AssertSqlSafe(sql))
        .bind(&id)
        .bind(&req.user_id)
        .execute(&state.pool)
        .await?;

    if result.rows_affected() > 0 {
        activity::record(
            &state.pool,
            Some(&user.id),
            &user.username,
            &format!("{kind}.share"),
            Some(&name),
            Some(&format!("with {target}")),
        )
        .await;
    }

    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(
    State(state): State<AppState>,
    user: AuthUser,
    Path((kind, id, target)): Path<(String, String, String)>,
) -> Result<StatusCode, ApiError> {
    let (table, share_table, col) = tables(&kind)?;
    let name = require_owner(&state, table, &user.id, &id).await?;

    let sql = format!("DELETE FROM {share_table} WHERE {col} = ? AND user_id = ?");
    let result = sqlx::query(AssertSqlSafe(sql))
        .bind(&id)
        .bind(&target)
        .execute(&state.pool)
        .await?;

    if result.rows_affected() > 0 {
        let target_name: Option<String> =
            sqlx::query_scalar("SELECT username FROM users WHERE id = ?")
                .bind(&target)
                .fetch_optional(&state.pool)
                .await?;

        activity::record(
            &state.pool,
            Some(&user.id),
            &user.username,
            &format!("{kind}.unshare"),
            Some(&name),
            Some(&format!("from {}", target_name.unwrap_or(target))),
        )
        .await;
    }

    Ok(StatusCode::NO_CONTENT)
}
