use axum::{
    extract::FromRequestParts,
    http::{header::AUTHORIZATION, request::Parts},
};
use jsonwebtoken::{DecodingKey, Validation, decode};

use crate::tokens::hash_token;
use crate::{AppState, auth::Claims, error::ApiError};

pub struct AuthUser {
    pub id: String,
    pub role: String,
    pub username: String,
}

pub struct AdminUser {
    pub id: String,
    pub username: String,
}

pub struct ApiTokenAuth {
    pub owner_id: String,
    pub owner_username: String,
    pub token_name: String,
}

impl FromRequestParts<AppState> for AdminUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let user = AuthUser::from_request_parts(parts, state).await?;
        if user.role != "admin" {
            return Err(ApiError::Forbidden);
        }
        Ok(AdminUser {
            id: user.id,
            username: user.username,
        })
    }
}

impl FromRequestParts<AppState> for ApiTokenAuth {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or(ApiError::Unauthorized)?;

        let row: Option<(String, String)> = sqlx::query_as(
            "UPDATE api_tokens SET last_used_at = datetime('now')
     WHERE token_hash = ? RETURNING owner_id, name",
        )
        .bind(hash_token(token))
        .fetch_optional(&state.pool)
        .await?;

        let (owner_id, token_name) = row.ok_or(ApiError::Unauthorized)?;

        let owner_username: String = sqlx::query_scalar("SELECT username FROM users WHERE id = ?")
            .bind(&owner_id)
            .fetch_one(&state.pool)
            .await?;

        Ok(ApiTokenAuth {
            owner_id,
            owner_username,
            token_name,
        })
    }
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or(ApiError::Unauthorized)?;

        let data = decode::<Claims>(
            token,
            &DecodingKey::from_secret(state.jwt_secret.as_bytes()),
            &Validation::default(),
        )
        .map_err(|_| ApiError::Unauthorized)?;

        let row: Option<(String, String)> =
            sqlx::query_as("SELECT role, username FROM users WHERE id = ?")
                .bind(&data.claims.sub)
                .fetch_optional(&state.pool)
                .await?;

        let (role, username) = row.ok_or(ApiError::Unauthorized)?;

        Ok(AuthUser {
            id: data.claims.sub,
            role,
            username,
        })
    }
}
