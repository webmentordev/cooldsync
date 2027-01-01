use axum::extract::multipart::Field;
use axum::{
    Json,
    body::Body,
    extract::{Multipart, Path, Query, State},
    http::{
        StatusCode,
        header::{CONTENT_DISPOSITION, CONTENT_TYPE},
    },
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio_util::io::ReaderStream;
use uuid::Uuid;

use crate::{
    AppState,
    access::{file_access, folder_label, require_folder_owner, valid_name},
    activity,
    error::ApiError,
    extract::AuthUser,
    images, s3,
};

pub const STORAGE_DIR: &str = "data/files";

pub fn storage_path(id: &str) -> String {
    format!("{STORAGE_DIR}/{id}")
}

#[derive(Serialize, sqlx::FromRow)]
pub struct File {
    pub id: String,
    pub owner_id: String,
    pub folder_id: Option<String>,
    pub name: String,
    pub size: i64,
    pub mime: String,
    pub storage: String,
    #[sqlx(default)]
    pub shared_count: i64,
    #[sqlx(default)]
    pub shared_with: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Deserialize)]
pub struct UploadQuery {
    folder_id: Option<String>,
    #[serde(default)]
    s3: bool,
    #[serde(default)]
    optimize: bool,
}

#[derive(Deserialize)]
pub struct Rename {
    name: String,
}

#[derive(Deserialize)]
pub struct MoveReq {
    parent_id: Option<String>,
}

#[allow(clippy::too_many_arguments)]
pub async fn finish_file(
    state: &AppState,
    owner_id: &str,
    folder_id: Option<&str>,
    id: &str,
    name: &str,
    mime: &str,
    size: i64,
    use_s3: bool,
    optimize: bool,
) -> Result<File, ApiError> {
    let path = storage_path(id);
    let storage = if use_s3 { "s3" } else { "local" };

    let optimized = if optimize {
        images::optimize(&state.pool, &path, name).await
    } else {
        None
    };
    let (name, mime, size) = match optimized {
        Some(o) => (o.name, o.mime.to_string(), o.size),
        None => (name.to_string(), mime.to_string(), size),
    };

    let result = async {
        if use_s3 {
            s3::put(&state.pool, id, &path).await?;
        }
        let name = unique_name(&state.pool, owner_id, folder_id, &name).await?;
        let file = sqlx::query_as::<_, File>(
            "INSERT INTO files (id, owner_id, folder_id, name, size, mime, storage)
             VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING *",
        )
        .bind(id)
        .bind(owner_id)
        .bind(folder_id)
        .bind(&name)
        .bind(size)
        .bind(&mime)
        .bind(storage)
        .fetch_one(&state.pool)
        .await?;
        Ok::<_, ApiError>(file)
    }
    .await;

    if result.is_err() {
        s3::remove(&state.pool, id, storage).await;
    }
    if use_s3 || result.is_err() {
        let _ = tokio::fs::remove_file(&path).await;
    }

    result
}

pub async fn save_upload(
    state: &AppState,
    owner_id: &str,
    folder_id: Option<&str>,
    mut field: Field<'_>,
    use_s3: bool,
    optimize: bool,
) -> Result<File, ApiError> {
    let name = valid_name(
        field
            .file_name()
            .ok_or(ApiError::BadRequest("Missing file name"))?,
    )?;

    if use_s3 {
        s3::require(&state.pool).await?;
    }

    let mime = field
        .content_type()
        .unwrap_or("application/octet-stream")
        .to_string();

    let id = Uuid::now_v7().to_string();
    let path = storage_path(&id);

    tokio::fs::create_dir_all(STORAGE_DIR).await?;
    let mut out = tokio::fs::File::create(&path).await?;
    let mut size: i64 = 0;

    let written: Result<(), ApiError> = async {
        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|_| ApiError::BadRequest("Upload interrupted"))?
        {
            size += chunk.len() as i64;
            out.write_all(&chunk).await?;
        }
        out.flush().await?;
        Ok(())
    }
    .await;

    if let Err(e) = written {
        let _ = tokio::fs::remove_file(&path).await;
        return Err(e);
    }

    finish_file(
        state, owner_id, folder_id, &id, &name, &mime, size, use_s3, optimize,
    )
    .await
}

pub async fn upload(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<UploadQuery>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<File>), ApiError> {
    if let Some(folder_id) = &q.folder_id {
        require_folder_owner(&state.pool, &user.id, folder_id).await?;
    }

    let field = multipart
        .next_field()
        .await
        .map_err(|_| ApiError::BadRequest("Invalid upload"))?
        .ok_or(ApiError::BadRequest("No file"))?;

    let file = save_upload(
        &state,
        &user.id,
        q.folder_id.as_deref(),
        field,
        q.s3,
        q.optimize,
    )
    .await?;

    activity::record(
        &state.pool,
        Some(&user.id),
        &user.username,
        "file.upload",
        Some(&file.name),
        None,
    )
    .await;

    Ok((StatusCode::CREATED, Json(file)))
}

pub async fn download(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    if !file_access(&state.pool, &user.id, &id).await? {
        return Err(ApiError::NotFound);
    }

    let (name, mime, storage): (String, String, String) =
        sqlx::query_as("SELECT name, mime, storage FROM files WHERE id = ?")
            .bind(&id)
            .fetch_one(&state.pool)
            .await?;

    let body = if storage == "s3" {
        s3::body(&state.pool, &id).await?
    } else {
        let file = tokio::fs::File::open(storage_path(&id))
            .await
            .map_err(|_| ApiError::NotFound)?;
        Body::from_stream(ReaderStream::new(file))
    };

    activity::record(
        &state.pool,
        Some(&user.id),
        &user.username,
        "file.download",
        Some(&name),
        None,
    )
    .await;

    Ok((
        [
            (CONTENT_TYPE, mime),
            (
                CONTENT_DISPOSITION,
                format!(
                    "attachment; filename*=UTF-8''{}",
                    urlencoding::encode(&name)
                ),
            ),
        ],
        body,
    ))
}

pub async fn rename(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(req): Json<Rename>,
) -> Result<Json<File>, ApiError> {
    let name = valid_name(&req.name)?;

    let old: Option<String> =
        sqlx::query_scalar("SELECT name FROM files WHERE id = ? AND owner_id = ?")
            .bind(&id)
            .bind(&user.id)
            .fetch_optional(&state.pool)
            .await?;
    let old = old.ok_or(ApiError::NotFound)?;

    let file: Option<File> = sqlx::query_as(
        "UPDATE files SET name = ?, updated_at = datetime('now')
         WHERE id = ? AND owner_id = ? RETURNING *",
    )
    .bind(&name)
    .bind(&id)
    .bind(&user.id)
    .fetch_optional(&state.pool)
    .await?;
    let file = file.ok_or(ApiError::NotFound)?;

    activity::record(
        &state.pool,
        Some(&user.id),
        &user.username,
        "file.rename",
        Some(&file.name),
        Some(&format!("from {old}")),
    )
    .await;

    Ok(Json(file))
}

pub async fn move_to(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(req): Json<MoveReq>,
) -> Result<Json<File>, ApiError> {
    if let Some(dest) = &req.parent_id {
        require_folder_owner(&state.pool, &user.id, dest).await?;
    }

    let current: Option<File> = sqlx::query_as("SELECT * FROM files WHERE id = ? AND owner_id = ?")
        .bind(&id)
        .bind(&user.id)
        .fetch_optional(&state.pool)
        .await?;
    let current = current.ok_or(ApiError::NotFound)?;

    if current.folder_id == req.parent_id {
        return Ok(Json(current));
    }

    let clash: bool = sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1 FROM files
            WHERE owner_id = ? AND COALESCE(folder_id, '') = COALESCE(?, '') AND name = ?
        )",
    )
    .bind(&user.id)
    .bind(&req.parent_id)
    .bind(&current.name)
    .fetch_one(&state.pool)
    .await?;
    if clash {
        return Err(ApiError::Conflict(
            "A file with this name already exists in the destination",
        ));
    }

    let file: Option<File> = sqlx::query_as(
        "UPDATE files SET folder_id = ?, updated_at = datetime('now')
         WHERE id = ? AND owner_id = ? RETURNING *",
    )
    .bind(&req.parent_id)
    .bind(&id)
    .bind(&user.id)
    .fetch_optional(&state.pool)
    .await?;
    let file = file.ok_or(ApiError::NotFound)?;

    let dest = folder_label(&state.pool, req.parent_id.as_deref()).await?;
    activity::record(
        &state.pool,
        Some(&user.id),
        &user.username,
        "file.move",
        Some(&file.name),
        Some(&format!("to {dest}")),
    )
    .await;

    Ok(Json(file))
}

pub async fn delete(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let deleted: Option<(String, String)> =
        sqlx::query_as("DELETE FROM files WHERE id = ? AND owner_id = ? RETURNING name, storage")
            .bind(&id)
            .bind(&user.id)
            .fetch_optional(&state.pool)
            .await?;
    let (name, storage) = deleted.ok_or(ApiError::NotFound)?;

    s3::remove(&state.pool, &id, &storage).await;

    activity::record(
        &state.pool,
        Some(&user.id),
        &user.username,
        "file.delete",
        Some(&name),
        None,
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

async fn unique_name(
    pool: &sqlx::SqlitePool,
    owner_id: &str,
    folder_id: Option<&str>,
    name: &str,
) -> Result<String, ApiError> {
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };

    let mut candidate = name.to_string();
    let mut n = 0;

    loop {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(
                SELECT 1 FROM files
                WHERE owner_id = ? AND COALESCE(folder_id, '') = COALESCE(?, '') AND name = ?
            )",
        )
        .bind(owner_id)
        .bind(folder_id)
        .bind(&candidate)
        .fetch_one(pool)
        .await?;

        if !exists {
            return Ok(candidate);
        }

        n += 1;
        candidate = format!("{stem}_{n}{ext}");
    }
}
