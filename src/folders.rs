use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    AppState,
    access::{folder_access, folder_label, require_folder_owner, valid_name},
    activity,
    error::ApiError,
    extract::AuthUser,
    files::File,
    s3,
};

#[derive(Serialize, sqlx::FromRow)]
pub struct Folder {
    pub id: String,
    pub owner_id: String,
    pub parent_id: Option<String>,
    pub name: String,
    #[sqlx(default)]
    pub item_count: i64,
    #[sqlx(default)]
    pub shared_count: i64,
    #[sqlx(default)]
    pub shared_with: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct Listing {
    folder: Option<Folder>,
    folders: Vec<Folder>,
    files: Vec<File>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct SharedFolder {
    #[sqlx(flatten)]
    #[serde(flatten)]
    folder: Folder,
    owner_username: String,
    owner_email: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct SharedFile {
    #[sqlx(flatten)]
    #[serde(flatten)]
    file: File,
    owner_username: String,
    owner_email: String,
}

#[derive(Serialize)]
pub struct SharedListing {
    folder: Option<Folder>,
    folders: Vec<SharedFolder>,
    files: Vec<SharedFile>,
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

#[derive(Deserialize)]
pub struct MoveReq {
    parent_id: Option<String>,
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
                (SELECT COUNT(*) FROM folders WHERE parent_id = f.id) AS item_count,
                CASE WHEN f.owner_id = ?1
                    THEN (SELECT COUNT(*) FROM folder_shares WHERE folder_id = f.id)
                    ELSE 0 END AS shared_count,
                CASE WHEN f.owner_id = ?1
                    THEN (SELECT group_concat(u.username, ', ')
                          FROM folder_shares s JOIN users u ON u.id = s.user_id
                          WHERE s.folder_id = f.id)
                    END AS shared_with
             FROM folders f
             WHERE f.owner_id = ?1 AND f.parent_id IS NULL
             ORDER BY f.name",
        )
        .bind(&user.id)
        .fetch_all(pool)
        .await?;
        let files = sqlx::query_as(
            "SELECT f.*,
                CASE WHEN f.owner_id = ?1
                    THEN (SELECT COUNT(*) FROM file_shares WHERE file_id = f.id)
                    ELSE 0 END AS shared_count,
                CASE WHEN f.owner_id = ?1
                    THEN (SELECT group_concat(u.username, ', ')
                          FROM file_shares s JOIN users u ON u.id = s.user_id
                          WHERE s.file_id = f.id)
                    END AS shared_with
             FROM files f
             WHERE f.owner_id = ?1 AND f.folder_id IS NULL
             ORDER BY f.name",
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
            (SELECT COUNT(*) FROM folders WHERE parent_id = f.id) AS item_count,
            CASE WHEN f.owner_id = ?1
                THEN (SELECT COUNT(*) FROM folder_shares WHERE folder_id = f.id)
                ELSE 0 END AS shared_count,
            CASE WHEN f.owner_id = ?1
                THEN (SELECT group_concat(u.username, ', ')
                      FROM folder_shares s JOIN users u ON u.id = s.user_id
                      WHERE s.folder_id = f.id)
                END AS shared_with
         FROM folders f
         WHERE f.parent_id = ?2
         ORDER BY f.name",
    )
    .bind(&user.id)
    .bind(&folder_id)
    .fetch_all(pool)
    .await?;
    let files = sqlx::query_as(
        "SELECT f.*,
            CASE WHEN f.owner_id = ?1
                THEN (SELECT COUNT(*) FROM file_shares WHERE file_id = f.id)
                ELSE 0 END AS shared_count,
            CASE WHEN f.owner_id = ?1
                THEN (SELECT group_concat(u.username, ', ')
                      FROM file_shares s JOIN users u ON u.id = s.user_id
                      WHERE s.file_id = f.id)
                END AS shared_with
         FROM files f
         WHERE f.folder_id = ?2
         ORDER BY f.name",
    )
    .bind(&user.id)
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
) -> Result<Json<SharedListing>, ApiError> {
    let folders = sqlx::query_as(
        "SELECT f.*,
            (SELECT COUNT(*) FROM files WHERE folder_id = f.id) +
            (SELECT COUNT(*) FROM folders WHERE parent_id = f.id) AS item_count,
            o.username AS owner_username,
            o.email AS owner_email
         FROM folders f
         JOIN folder_shares s ON s.folder_id = f.id
         JOIN users o ON o.id = f.owner_id
         WHERE s.user_id = ?
         ORDER BY f.name",
    )
    .bind(&user.id)
    .fetch_all(&state.pool)
    .await?;

    let files = sqlx::query_as(
        "SELECT f.*,
            o.username AS owner_username,
            o.email AS owner_email
         FROM files f
         JOIN file_shares s ON s.file_id = f.id
         JOIN users o ON o.id = f.owner_id
         WHERE s.user_id = ?
         ORDER BY f.name",
    )
    .bind(&user.id)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(SharedListing {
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

pub async fn move_to(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(req): Json<MoveReq>,
) -> Result<Json<Folder>, ApiError> {
    if let Some(dest) = &req.parent_id {
        require_folder_owner(&state.pool, &user.id, dest).await?;
    }

    let current: Option<Folder> =
        sqlx::query_as("SELECT * FROM folders WHERE id = ? AND owner_id = ?")
            .bind(&id)
            .bind(&user.id)
            .fetch_optional(&state.pool)
            .await?;
    let current = current.ok_or(ApiError::NotFound)?;

    if current.parent_id == req.parent_id {
        return Ok(Json(current));
    }

    if let Some(dest) = &req.parent_id {
        let cycle: bool = sqlx::query_scalar(
            "WITH RECURSIVE down(id) AS (
                SELECT id FROM folders WHERE id = ?1
                UNION ALL
                SELECT f.id FROM folders f JOIN down d ON f.parent_id = d.id
            )
            SELECT EXISTS(SELECT 1 FROM down WHERE id = ?2)",
        )
        .bind(&id)
        .bind(dest)
        .fetch_one(&state.pool)
        .await?;
        if cycle {
            return Err(ApiError::BadRequest(
                "Cannot move a folder into itself or its subfolders",
            ));
        }
    }

    let clash: bool = sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1 FROM folders
            WHERE owner_id = ? AND COALESCE(parent_id, '') = COALESCE(?, '') AND name = ?
        )",
    )
    .bind(&user.id)
    .bind(&req.parent_id)
    .bind(&current.name)
    .fetch_one(&state.pool)
    .await?;
    if clash {
        return Err(ApiError::Conflict(
            "A folder with this name already exists in the destination",
        ));
    }

    let folder: Option<Folder> = sqlx::query_as(
        "UPDATE folders SET parent_id = ?, updated_at = datetime('now')
         WHERE id = ? AND owner_id = ? RETURNING *",
    )
    .bind(&req.parent_id)
    .bind(&id)
    .bind(&user.id)
    .fetch_optional(&state.pool)
    .await?;
    let folder = folder.ok_or(ApiError::NotFound)?;

    let dest = folder_label(&state.pool, req.parent_id.as_deref()).await?;
    activity::record(
        &state.pool,
        Some(&user.id),
        &user.username,
        "folder.move",
        Some(&folder.name),
        Some(&format!("to {dest}")),
    )
    .await;

    Ok(Json(folder))
}

pub async fn delete(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let stored: Vec<(String, String)> = sqlx::query_as(
        "WITH RECURSIVE down(id) AS (
            SELECT id FROM folders WHERE id = ?1 AND owner_id = ?2
            UNION ALL
            SELECT f.id FROM folders f JOIN down d ON f.parent_id = d.id
        )
        SELECT id, storage FROM files WHERE folder_id IN (SELECT id FROM down)",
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

    for (file_id, storage) in stored {
        s3::remove(&state.pool, &file_id, &storage).await;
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
