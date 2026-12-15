use axum::{
    Json,
    extract::{Multipart, Query, State},
    http::StatusCode,
};
use serde::Deserialize;
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::{
    AppState,
    access::valid_name,
    error::ApiError,
    extract::ApiTokenAuth,
    files::{File, save_upload},
};

#[derive(Deserialize)]
pub struct PublicUploadQuery {
    folder: Option<String>,
    share_with: Option<String>,
}

async fn ensure_folder_path(
    pool: &SqlitePool,
    owner_id: &str,
    path: &str,
) -> Result<String, ApiError> {
    let mut parent: Option<String> = None;

    for segment in path.split('/').filter(|s| !s.trim().is_empty()) {
        let name = valid_name(segment)?;

        sqlx::query(
            "INSERT OR IGNORE INTO folders (id, owner_id, parent_id, name) VALUES (?, ?, ?, ?)",
        )
        .bind(Uuid::now_v7().to_string())
        .bind(owner_id)
        .bind(&parent)
        .bind(&name)
        .execute(pool)
        .await?;

        let id: String = sqlx::query_scalar(
            "SELECT id FROM folders
             WHERE owner_id = ? AND COALESCE(parent_id, '') = COALESCE(?, '') AND name = ?",
        )
        .bind(owner_id)
        .bind(&parent)
        .bind(&name)
        .fetch_one(pool)
        .await?;

        parent = Some(id);
    }

    parent.ok_or(ApiError::BadRequest("Invalid folder"))
}

pub async fn upload(
    State(state): State<AppState>,
    auth: ApiTokenAuth,
    Query(q): Query<PublicUploadQuery>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<File>), ApiError> {
    let pool = &state.pool;

    let share_user: Option<String> = match q
        .share_with
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(who) => {
            let id: Option<String> = sqlx::query_scalar(
                "SELECT id FROM users WHERE email = ? COLLATE NOCASE OR username = ?",
            )
            .bind(who)
            .bind(who)
            .fetch_optional(pool)
            .await?;
            Some(id.ok_or(ApiError::BadRequest("User not found"))?)
        }
        None => None,
    };

    let folder_id = match q.folder.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(path) => Some(ensure_folder_path(pool, &auth.owner_id, path).await?),
        None => None,
    };

    let field = multipart
        .next_field()
        .await
        .map_err(|_| ApiError::BadRequest("Invalid upload"))?
        .ok_or(ApiError::BadRequest("No file"))?;

    let file = save_upload(&state, &auth.owner_id, folder_id.as_deref(), field).await?;

    if let Some(user_id) = share_user {
        if user_id != auth.owner_id {
            sqlx::query("INSERT OR IGNORE INTO file_shares (file_id, user_id) VALUES (?, ?)")
                .bind(&file.id)
                .bind(&user_id)
                .execute(pool)
                .await?;
        }
    }

    Ok((StatusCode::CREATED, Json(file)))
}
