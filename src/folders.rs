use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    AppState,
    access::{folder_access, require_folder_owner, valid_name},
    activity,
    error::ApiError,
    extract::AuthUser,
    files::{File, storage_path},
};

#[derive(Serialize, sqlx::FromRow)]
pub struct Folder {
    pub id: String,
    pub owner_id: String,
    pub parent_id: Option<String>,
    pub name: String,
    #[sqlx(default)]
    pub item_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct Listing {
    folder: Option<Folder>,
    folders: Vec<Folder>,
    files: Vec<File>,
}

#[derive(Deserialize)]
pub struct BrowseQuery {
    folder_id: Option<String>,
}

#[derive(Deserialize)]
pub struct CreateFolder {
    name: String,
    parent_id: Option<String>,
}

#[derive(Deserialize)]
pub struct Rename {
    name: String,
}

pub async fn browse(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<BrowseQuery>,
) -> Result<Json<Listing>, ApiError> {
    let pool = &state.pool;

    let Some(folder_id) = q.folder_id else {
        let folders = sqlx::query_as(
            "SELECT f.*,
                (SELECT COUNT(*) FROM files WHERE folder_id = f.id) +
                (SELECT COUNT(*) FROM folders WHERE parent_id = f.id) AS item_count
             FROM folders f
             WHERE f.owner_id = ? AND f.parent_id IS NULL
             ORDER BY f.name",
        )
        .bind(&user.id)
        .fetch_all(pool)
        .await?;
        let files = sqlx::query_as(
            "SELECT * FROM files WHERE owner_id = ? AND folder_id IS NULL ORDER BY name",
        )
        .bind(&user.id)
        .fetch_all(pool)
        .await?;
        return Ok(Json(Listing {
            folder: None,
            folders,
            files,
        }));
    };

    if !folder_access(pool, &user.id, &folder_id).await? {
        return Err(ApiError::NotFound);
    }

    let mut folder: Folder = sqlx::query_as("SELECT * FROM folders WHERE id = ?")
        .bind(&folder_id)
        .fetch_one(pool)
        .await?;

    let parent_ok = match &folder.parent_id {
        Some(p) => folder_access(pool, &user.id, p).await?,
        None => true,
    };
    if !parent_ok {
        folder.parent_id = None;
    }

    let folders = sqlx::query_as(
        "SELECT f.*,
            (SELECT COUNT(*) FROM files WHERE folder_id = f.id) +
            (SELECT COUNT(*) FROM folders WHERE parent_id = f.id) AS item_count
         FROM folders f
         WHERE f.parent_id = ?
         ORDER BY f.name",
    )
    .bind(&folder_id)
    .fetch_all(pool)
    .await?;
    let files = sqlx::query_as("SELECT * FROM files WHERE folder_id = ? ORDER BY name")
        .bind(&folder_id)
        .fetch_all(pool)
        .await?;

    Ok(Json(Listing {
        folder: Some(folder),
        folders,
        files,
    }))
}

pub async fn shared(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<Listing>, ApiError> {
    let folders = sqlx::query_as(
        "SELECT f.*,
            (SELECT COUNT(*) FROM files WHERE folder_id = f.id) +
            (SELECT COUNT(*) FROM folders WHERE parent_id = f.id) AS item_count
         FROM folders f
         JOIN folder_shares s ON s.folder_id = f.id
         WHERE s.user_id = ?
         ORDER BY f.name",
    )
    .bind(&user.id)
    .fetch_all(&state.pool)
    .await?;

    let files = sqlx::query_as(
        "SELECT f.* FROM files f
         JOIN file_shares s ON s.file_id = f.id
         WHERE s.user_id = ? ORDER BY f.name",
    )
    .bind(&user.id)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(Listing {
        folder: None,
        folders,
        files,
    }))
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<CreateFolder>,
) -> Result<(StatusCode, Json<Folder>), ApiError> {
    let name = valid_name(&req.name)?;

    if let Some(parent) = &req.parent_id {
        require_folder_owner(&state.pool, &user.id, parent).await?;
    }

    let folder: Folder = sqlx::query_as(
        "INSERT INTO folders (id, owner_id, parent_id, name) VALUES (?, ?, ?, ?) RETURNING *",
    )
    .bind(Uuid::now_v7().to_string())
    .bind(&user.id)
    .bind(&req.parent_id)
    .bind(&name)
    .fetch_one(&state.pool)
    .await?;

    activity::record(
        &state.pool,
        Some(&user.id),
        &user.username,
        "folder.create",
        Some(&folder.name),
        None,
    )
    .await;

    Ok((StatusCode::CREATED, Json(folder)))
}

pub async fn rename(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(req): Json<Rename>,
) -> Result<Json<Folder>, ApiError> {
    let name = valid_name(&req.name)?;

    let old: Option<String> =
        sqlx::query_scalar("SELECT name FROM folders WHERE id = ? AND owner_id = ?")
            .bind(&id)
            .bind(&user.id)
            .fetch_optional(&state.pool)
            .await?;
    let old = old.ok_or(ApiError::NotFound)?;

    let folder: Option<Folder> = sqlx::query_as(
        "UPDATE folders SET name = ?, updated_at = datetime('now')
         WHERE id = ? AND owner_id = ? RETURNING *",
    )
    .bind(&name)
    .bind(&id)
    .bind(&user.id)
    .fetch_optional(&state.pool)
    .await?;
    let folder = folder.ok_or(ApiError::NotFound)?;

    activity::record(
        &state.pool,
        Some(&user.id),
        &user.username,
        "folder.rename",
        Some(&folder.name),
        Some(&format!("from {old}")),
    )
    .await;

    Ok(Json(folder))
}

pub async fn delete(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let file_ids: Vec<String> = sqlx::query_scalar(
        "WITH RECURSIVE down(id) AS (
            SELECT id FROM folders WHERE id = ?1 AND owner_id = ?2
            UNION ALL
            SELECT f.id FROM folders f JOIN down d ON f.parent_id = d.id
        )
        SELECT id FROM files WHERE folder_id IN (SELECT id FROM down)",
    )
    .bind(&id)
    .bind(&user.id)
    .fetch_all(&state.pool)
    .await?;

    let name: Option<String> =
        sqlx::query_scalar("DELETE FROM folders WHERE id = ? AND owner_id = ? RETURNING name")
            .bind(&id)
            .bind(&user.id)
            .fetch_optional(&state.pool)
            .await?;
    let name = name.ok_or(ApiError::NotFound)?;

    for file_id in file_ids {
        let _ = tokio::fs::remove_file(storage_path(&file_id)).await;
    }

    activity::record(
        &state.pool,
        Some(&user.id),
        &user.username,
        "folder.delete",
        Some(&name),
        None,
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}
