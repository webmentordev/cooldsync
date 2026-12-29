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
    activity,
    error::ApiError,
    extract::ApiTokenAuth,
    files::{File, save_upload},
};

#[derive(Deserialize)]
pub struct PublicUploadQuery {
    folder: Option<String>,
    share_with: Option<String>,
    #[serde(default)]
    s3: bool,
    #[serde(default)]
    optimize: bool,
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

    let share_user: Option<(String, String)> = match q
        .share_with
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(who) => {
            let found: Option<(String, String)> = sqlx::query_as(
                "SELECT id, username FROM users WHERE email = ? COLLATE NOCASE OR username = ?",
            )
            .bind(who)
            .bind(who)
            .fetch_optional(pool)
            .await?;
            Some(found.ok_or(ApiError::BadRequest("User not found"))?)
        }
        None => None,
    };

    let folder_path = q
        .folder
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let folder_id = match &folder_path {
        Some(path) => Some(ensure_folder_path(pool, &auth.owner_id, path).await?),
        None => None,
    };

    let field = multipart
        .next_field()
        .await
        .map_err(|_| ApiError::BadRequest("Invalid upload"))?
        .ok_or(ApiError::BadRequest("No file"))?;

    let file = save_upload(
        &state,
        &auth.owner_id,
        folder_id.as_deref(),
        field,
        q.s3,
        q.optimize,
    )
    .await?;

    let mut detail = format!("via API token \"{}\"", auth.token_name);
    if let Some(path) = &folder_path {
        detail.push_str(&format!(", in {path}"));
    }

    if let Some((user_id, username)) = share_user {
        if user_id != auth.owner_id {
            sqlx::query("INSERT OR IGNORE INTO file_shares (file_id, user_id) VALUES (?, ?)")
                .bind(&file.id)
                .bind(&user_id)
                .execute(pool)
                .await?;
            detail.push_str(&format!(", shared with {username}"));
        }
    }

    activity::record(
        pool,
        Some(&auth.owner_id),
        &auth.owner_username,
        "file.upload",
        Some(&file.name),
        Some(&detail),
    )
    .await;

    Ok((StatusCode::CREATED, Json(file)))
}
