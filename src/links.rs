use axum::{
    Json,
    body::Body,
    extract::{Path, State},
    http::{StatusCode, header},
    response::IntoResponse,
};
use rand::{Rng, distributions::Alphanumeric};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio_util::io::ReaderStream;
use uuid::Uuid;

use crate::{
    AppState, activity,
    error::ApiError,
    extract::{AdminUser, AuthUser},
    files::storage_path,
    s3,
};

const INLINE_TYPES: [&str; 10] = [
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/webp",
    "image/avif",
    "video/mp4",
    "video/webm",
    "audio/mpeg",
    "audio/ogg",
    "audio/wav",
];

#[derive(Serialize, sqlx::FromRow)]
pub struct Link {
    id: String,
    token: String,
    permanent: bool,
    expires_at: Option<String>,
}

#[derive(Deserialize)]
pub struct CreateLink {
    permanent: bool,
}

pub async fn init(pool: &SqlitePool) -> anyhow::Result<()> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS file_links (
            id         TEXT PRIMARY KEY NOT NULL,
            file_id    TEXT NOT NULL REFERENCES files(id) ON DELETE CASCADE,
            token      TEXT NOT NULL UNIQUE,
            permanent  INTEGER NOT NULL,
            expires_at TEXT,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            UNIQUE (file_id, permanent)
        )",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS link_settings (
            id          INTEGER PRIMARY KEY CHECK (id = 1),
            expiry_days INTEGER NOT NULL DEFAULT 7
        )",
    )
    .execute(pool)
    .await?;
    sqlx::query("INSERT OR IGNORE INTO link_settings (id) VALUES (1)")
        .execute(pool)
        .await?;

    Ok(())
}

#[derive(Serialize, Deserialize)]
pub struct LinkSettings {
    expiry_days: i64,
}

async fn load_days(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT expiry_days FROM link_settings WHERE id = 1")
        .fetch_one(pool)
        .await
}

pub async fn settings(
    State(state): State<AppState>,
    _user: AuthUser,
) -> Result<Json<LinkSettings>, ApiError> {
    let expiry_days = load_days(&state.pool).await?;
    Ok(Json(LinkSettings { expiry_days }))
}

pub async fn save_settings(
    State(state): State<AppState>,
    admin: AdminUser,
    Json(req): Json<LinkSettings>,
) -> Result<StatusCode, ApiError> {
    if !(1..=365).contains(&req.expiry_days) {
        return Err(ApiError::BadRequest("Expiry must be 1 to 365 days"));
    }

    sqlx::query("UPDATE link_settings SET expiry_days = ? WHERE id = 1")
        .bind(req.expiry_days)
        .execute(&state.pool)
        .await?;

    let detail = format!("links expire after {} days", req.expiry_days);
    activity::record(
        &state.pool,
        Some(&admin.id),
        &admin.username,
        "settings.links",
        None,
        Some(&detail),
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

async fn require_owner(
    pool: &SqlitePool,
    user_id: &str,
    file_id: &str,
) -> Result<String, ApiError> {
    let name: Option<String> =
        sqlx::query_scalar("SELECT name FROM files WHERE id = ? AND owner_id = ?")
            .bind(file_id)
            .bind(user_id)
            .fetch_optional(pool)
            .await?;
    name.ok_or(ApiError::NotFound)
}

async fn remove_expired(pool: &SqlitePool, file_id: &str) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM file_links WHERE file_id = ? AND expires_at <= datetime('now')")
        .bind(file_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
    Path(file_id): Path<String>,
) -> Result<Json<Vec<Link>>, ApiError> {
    require_owner(&state.pool, &user.id, &file_id).await?;
    remove_expired(&state.pool, &file_id).await?;

    let links = sqlx::query_as(
        "SELECT id, token, permanent, expires_at FROM file_links
         WHERE file_id = ? ORDER BY permanent",
    )
    .bind(&file_id)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(links))
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Path(file_id): Path<String>,
    Json(req): Json<CreateLink>,
) -> Result<Json<Link>, ApiError> {
    let name = require_owner(&state.pool, &user.id, &file_id).await?;
    remove_expired(&state.pool, &file_id).await?;

    let days = load_days(&state.pool).await?;

    let token: String = rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(32)
        .map(char::from)
        .collect();

    let inserted = sqlx::query(
        "INSERT OR IGNORE INTO file_links (id, file_id, token, permanent, expires_at)
         VALUES (?1, ?2, ?3, ?4, CASE WHEN ?4 THEN NULL ELSE datetime('now', '+' || ?5 || ' days') END)",
    )
    .bind(Uuid::now_v7().to_string())
    .bind(&file_id)
    .bind(&token)
    .bind(req.permanent)
    .bind(days)
    .execute(&state.pool)
    .await?;

    let link: Link = sqlx::query_as(
        "SELECT id, token, permanent, expires_at FROM file_links
         WHERE file_id = ? AND permanent = ?",
    )
    .bind(&file_id)
    .bind(req.permanent)
    .fetch_one(&state.pool)
    .await?;

    if inserted.rows_affected() > 0 {
        let detail = if req.permanent {
            "never expires".to_string()
        } else {
            format!("{days} days")
        };
        activity::record(
            &state.pool,
            Some(&user.id),
            &user.username,
            "file.link.create",
            Some(&name),
            Some(&detail),
        )
        .await;
    }

    Ok(Json(link))
}

pub async fn delete(
    State(state): State<AppState>,
    user: AuthUser,
    Path((file_id, link_id)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let name = require_owner(&state.pool, &user.id, &file_id).await?;

    sqlx::query("DELETE FROM file_links WHERE id = ? AND file_id = ?")
        .bind(&link_id)
        .bind(&file_id)
        .execute(&state.pool)
        .await?;

    activity::record(
        &state.pool,
        Some(&user.id),
        &user.username,
        "file.link.delete",
        Some(&name),
        None,
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn open(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let file: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT f.id, f.name, f.mime, f.storage
         FROM file_links l JOIN files f ON f.id = l.file_id
         WHERE l.token = ? AND (l.expires_at IS NULL OR l.expires_at > datetime('now'))",
    )
    .bind(&token)
    .fetch_optional(&state.pool)
    .await?;
    let (id, name, mime, storage) = file.ok_or(ApiError::NotFound)?;

    let body = if storage == "s3" {
        s3::body(&state.pool, &id).await?
    } else {
        let file = tokio::fs::File::open(storage_path(&id))
            .await
            .map_err(|_| ApiError::NotFound)?;
        Body::from_stream(ReaderStream::new(file))
    };

    let disposition = if INLINE_TYPES.contains(&mime.as_str()) {
        "inline"
    } else {
        "attachment"
    };

    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (
                header::CONTENT_DISPOSITION,
                format!(
                    "{disposition}; filename*=UTF-8''{}",
                    urlencoding::encode(&name)
                ),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
            (header::REFERRER_POLICY, "no-referrer".to_string()),
            (header::CACHE_CONTROL, "private, no-store".to_string()),
        ],
        body,
    ))
}
