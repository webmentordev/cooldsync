use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};
use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{AppState, activity};

const TOKEN_TTL_SECS: u64 = 60 * 60 * 3600;

#[derive(Deserialize)]
pub struct LoginRequest {
    login: String,
    password: String,
}

#[derive(Serialize)]
pub struct LoginResponse {
    token: String,
    token_type: &'static str,
    expires_in: u64,
}

#[derive(Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub iat: u64,
    pub exp: u64,
}

pub enum AuthError {
    InvalidCredentials,
    Internal,
}

impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        let (status, msg) = match self {
            AuthError::InvalidCredentials => (StatusCode::UNAUTHORIZED, "Invalid credentials"),
            AuthError::Internal => (StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong"),
        };
        (status, Json(json!({ "error": msg }))).into_response()
    }
}

fn internal<E: std::fmt::Display>(e: E) -> AuthError {
    eprintln!("auth error: {e}");
    AuthError::Internal
}

fn dummy_hash() -> &'static str {
    static HASH: OnceLock<String> = OnceLock::new();
    HASH.get_or_init(|| {
        let salt = SaltString::generate(&mut OsRng);
        Argon2::default()
            .hash_password(b"dummy-password", &salt)
            .expect("dummy hash")
            .to_string()
    })
}

pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, AuthError> {
    let row: Option<(String, String, String)> = sqlx::query_as(
        "SELECT id, password_hash, username FROM users
         WHERE email = ? COLLATE NOCASE OR username = ?",
    )
    .bind(&req.login)
    .bind(&req.login)
    .fetch_optional(&state.pool)
    .await
    .map_err(internal)?;

    let (found, hash) = match row {
        Some((id, hash, username)) => (Some((id, username)), hash),
        None => (None, dummy_hash().to_string()),
    };

    let password = req.password;
    let valid = tokio::task::spawn_blocking(move || {
        let parsed = PasswordHash::new(&hash).ok()?;
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .ok()
    })
    .await
    .map_err(internal)?
    .is_some();

    let (user_id, username) = match (valid, found) {
        (true, Some(user)) => user,
        (_, found) => {
            let (id, name, reason) = match &found {
                Some((id, username)) => (Some(id.as_str()), username.as_str(), "wrong password"),
                None => (None, req.login.as_str(), "unknown user"),
            };
            activity::record(
                &state.pool,
                id,
                name,
                "auth.login_failed",
                None,
                Some(reason),
            )
            .await;
            return Err(AuthError::InvalidCredentials);
        }
    };

    activity::record(
        &state.pool,
        Some(&user_id),
        &username,
        "auth.login",
        None,
        None,
    )
    .await;

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(internal)?
        .as_secs();

    let claims = Claims {
        sub: user_id,
        iat: now,
        exp: now + TOKEN_TTL_SECS,
    };

    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.jwt_secret.as_bytes()),
    )
    .map_err(internal)?;

    Ok(Json(LoginResponse {
        token,
        token_type: "Bearer",
        expires_in: TOKEN_TTL_SECS,
    }))
}
