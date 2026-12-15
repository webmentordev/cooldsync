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
}

pub struct ApiTokenAuth {
    pub owner_id: String,
}

pub struct AdminUser {
    pub id: String,
}

impl FromRequestParts<AppState> for AdminUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let user = AuthUser::from_request_parts(parts, state).await?;
        if user.role != "admin" {
            return Err(ApiError::Forbidden);
        }
        Ok(AdminUser { id: user.id })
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

        let owner_id: Option<String> = sqlx::query_scalar(
            "UPDATE api_tokens SET last_used_at = datetime('now')
             WHERE token_hash = ? RETURNING owner_id",
        )
        .bind(hash_token(token))
        .fetch_optional(&state.pool)
        .await?;

        Ok(ApiTokenAuth {
            owner_id: owner_id.ok_or(ApiError::Unauthorized)?,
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

        let role: Option<String> = sqlx::query_scalar("SELECT role FROM users WHERE id = ?")
            .bind(&data.claims.sub)
            .fetch_optional(&state.pool)
            .await?;

        Ok(AuthUser {
            id: data.claims.sub,
            role: role.ok_or(ApiError::Unauthorized)?,
        })
    }
}
