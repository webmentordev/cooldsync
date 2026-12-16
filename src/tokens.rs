use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use rand::{Rng, distributions::Alphanumeric};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{AppState, activity, error::ApiError, extract::AdminUser};

pub fn hash_token(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}

#[derive(Serialize, sqlx::FromRow)]
pub struct TokenInfo {
    pub id: String,
    pub name: String,
    pub token_prefix: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
}

#[derive(Serialize)]
pub struct CreatedToken {
    #[serde(flatten)]
    info: TokenInfo,
    token: String,
}

#[derive(Deserialize)]
pub struct CreateToken {
    name: String,
}

pub async fn list(
    State(state): State<AppState>,
    admin: AdminUser,
) -> Result<Json<Vec<TokenInfo>>, ApiError> {
    let tokens = sqlx::query_as(
        "SELECT id, name, token_prefix, created_at, last_used_at
         FROM api_tokens WHERE owner_id = ? ORDER BY created_at DESC",
    )
    .bind(&admin.id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(tokens))
}

pub async fn create(
    State(state): State<AppState>,
    admin: AdminUser,
    Json(req): Json<CreateToken>,
) -> Result<(StatusCode, Json<CreatedToken>), ApiError> {
    let name = req.name.trim().to_string();
    if name.is_empty() || name.len() > 100 {
        return Err(ApiError::BadRequest("Invalid name"));
    }

    let secret: String = rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(40)
        .map(char::from)
        .collect();
    let token = format!("cs_{secret}");
    let prefix = token[..8].to_string();

    let info: TokenInfo = sqlx::query_as(
        "INSERT INTO api_tokens (id, owner_id, name, token_hash, token_prefix)
         VALUES (?, ?, ?, ?, ?)
         RETURNING id, name, token_prefix, created_at, last_used_at",
    )
    .bind(Uuid::now_v7().to_string())
    .bind(&admin.id)
    .bind(&name)
    .bind(hash_token(&token))
    .bind(&prefix)
    .fetch_one(&state.pool)
    .await?;

    activity::record(
        &state.pool,
        Some(&admin.id),
        &admin.username,
        "token.create",
        Some(&info.name),
        None,
    )
    .await;

    Ok((StatusCode::CREATED, Json(CreatedToken { info, token })))
}

pub async fn delete(
    State(state): State<AppState>,
    admin: AdminUser,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let name: Option<String> =
        sqlx::query_scalar("DELETE FROM api_tokens WHERE id = ? AND owner_id = ? RETURNING name")
            .bind(&id)
            .bind(&admin.id)
            .fetch_optional(&state.pool)
            .await?;
    let name = name.ok_or(ApiError::NotFound)?;

    activity::record(
        &state.pool,
        Some(&admin.id),
        &admin.username,
        "token.revoke",
        Some(&name),
        None,
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}
