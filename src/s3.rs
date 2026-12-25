use axum::{Json, body::Body, extract::State, http::StatusCode};
use object_store::{
    ObjectStore, WriteMultipart,
    aws::{AmazonS3, AmazonS3Builder},
    path::Path,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::io::AsyncReadExt;

use crate::{
    AppState, activity,
    error::ApiError,
    extract::{AdminUser, AuthUser},
    files::storage_path,
};

const MIN_PART_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Serialize, Deserialize, Clone)]
pub struct S3Config {
    endpoint: String,
    region: String,
    bucket: String,
    access_key: String,
    secret_key: String,
}

#[derive(Serialize)]
pub struct S3View {
    configured: bool,
    endpoint: String,
    region: String,
    bucket: String,
    access_key: String,
}

fn failed(e: impl std::fmt::Display) -> ApiError {
    eprintln!("s3 error: {e}");
    ApiError::BadRequest("S3 request failed, check the S3 settings")
}

fn key(id: &str) -> Path {
    Path::from(format!("cooldsync/{id}"))
}

fn client(config: &S3Config) -> Result<AmazonS3, ApiError> {
    let mut builder = AmazonS3Builder::new()
        .with_region(&config.region)
        .with_bucket_name(&config.bucket)
        .with_access_key_id(&config.access_key)
        .with_secret_access_key(&config.secret_key);

    if !config.endpoint.is_empty() {
        builder = builder
            .with_endpoint(&config.endpoint)
            .with_allow_http(config.endpoint.starts_with("http://"));
    }

    builder.build().map_err(failed)
}

async fn load(pool: &SqlitePool) -> Result<Option<S3Config>, ApiError> {
    let value: Option<String> = sqlx::query_scalar("SELECT value FROM settings WHERE key = 's3'")
        .fetch_optional(pool)
        .await?;

    value
        .map(|v| serde_json::from_str(&v).map_err(|_| ApiError::Internal))
        .transpose()
}

pub async fn require(pool: &SqlitePool) -> Result<AmazonS3, ApiError> {
    let config = load(pool)
        .await?
        .ok_or(ApiError::BadRequest("S3 is not configured"))?;
    client(&config)
}

pub async fn put(pool: &SqlitePool, id: &str, path: &str) -> Result<(), ApiError> {
    let store = require(pool).await?;
    let mut file = tokio::fs::File::open(path).await?;
    let len = file.metadata().await?.len();

    if len <= MIN_PART_BYTES {
        let mut bytes = Vec::with_capacity(len as usize);
        file.read_to_end(&mut bytes).await?;
        store.put(&key(id), bytes.into()).await.map_err(failed)?;
        return Ok(());
    }

    let part_size = MIN_PART_BYTES.max(len / 9000 + 1) as usize;
    let upload = store.put_multipart(&key(id)).await.map_err(failed)?;
    let mut writer = WriteMultipart::new_with_chunk_size(upload, part_size);
    let mut buffer = vec![0; 1024 * 1024];

    let sent: Result<(), ApiError> = async {
        loop {
            let n = file.read(&mut buffer).await?;
            if n == 0 {
                return Ok(());
            }
            writer.wait_for_capacity(2).await.map_err(failed)?;
            writer.write(&buffer[..n]);
        }
    }
    .await;

    if let Err(e) = sent {
        let _ = writer.abort().await;
        return Err(e);
    }

    writer.finish().await.map_err(failed)?;
    Ok(())
}

pub async fn body(pool: &SqlitePool, id: &str) -> Result<Body, ApiError> {
    let store = require(pool).await?;
    let object = store.get(&key(id)).await.map_err(failed)?;
    Ok(Body::from_stream(object.into_stream()))
}

pub async fn remove(pool: &SqlitePool, id: &str, storage: &str) {
    if storage != "s3" {
        let _ = tokio::fs::remove_file(storage_path(id)).await;
        return;
    }

    if let Ok(store) = require(pool).await {
        if let Err(e) = store.delete(&key(id)).await {
            eprintln!("s3 delete failed for {id}: {e}");
        }
    }
}

async fn has_files(pool: &SqlitePool) -> Result<bool, ApiError> {
    let found = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM files WHERE storage = 's3')")
        .fetch_one(pool)
        .await?;
    Ok(found)
}

#[derive(Serialize)]
pub struct S3Status {
    configured: bool,
}

pub async fn status(
    State(state): State<AppState>,
    _user: AuthUser,
) -> Result<Json<S3Status>, ApiError> {
    let configured = load(&state.pool).await?.is_some();
    Ok(Json(S3Status { configured }))
}

pub async fn show(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Result<Json<S3View>, ApiError> {
    let view = match load(&state.pool).await? {
        Some(c) => S3View {
            configured: true,
            endpoint: c.endpoint,
            region: c.region,
            bucket: c.bucket,
            access_key: c.access_key,
        },
        None => S3View {
            configured: false,
            endpoint: String::new(),
            region: String::new(),
            bucket: String::new(),
            access_key: String::new(),
        },
    };
    Ok(Json(view))
}

pub async fn save(
    State(state): State<AppState>,
    admin: AdminUser,
    Json(mut config): Json<S3Config>,
) -> Result<StatusCode, ApiError> {
    for field in [
        &mut config.endpoint,
        &mut config.region,
        &mut config.bucket,
        &mut config.access_key,
        &mut config.secret_key,
    ] {
        *field = field.trim().to_string();
    }

    let current = load(&state.pool).await?;

    if config.secret_key.is_empty() {
        if let Some(c) = &current {
            config.secret_key = c.secret_key.clone();
        }
    }

    if config.region.is_empty()
        || config.bucket.is_empty()
        || config.access_key.is_empty()
        || config.secret_key.is_empty()
    {
        return Err(ApiError::BadRequest(
            "Region, bucket, access key and secret key are required",
        ));
    }

    if let Some(c) = &current {
        let moved = c.bucket != config.bucket || c.endpoint != config.endpoint;
        if moved && has_files(&state.pool).await? {
            return Err(ApiError::Conflict(
                "Files are stored in S3, so the bucket and endpoint cannot change",
            ));
        }
    }

    let store = client(&config)?;
    let probe = key(".connection-test");
    store
        .put(&probe, "ok".as_bytes().to_vec().into())
        .await
        .map_err(failed)?;
    store.delete(&probe).await.map_err(failed)?;

    let value = serde_json::to_string(&config).map_err(|_| ApiError::Internal)?;
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES ('s3', ?)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
    )
    .bind(value)
    .execute(&state.pool)
    .await?;

    activity::record(
        &state.pool,
        Some(&admin.id),
        &admin.username,
        "settings.s3.save",
        Some(&config.bucket),
        None,
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn clear(
    State(state): State<AppState>,
    admin: AdminUser,
) -> Result<StatusCode, ApiError> {
    if has_files(&state.pool).await? {
        return Err(ApiError::Conflict("Delete the files stored in S3 first"));
    }

    sqlx::query("DELETE FROM settings WHERE key = 's3'")
        .execute(&state.pool)
        .await?;

    activity::record(
        &state.pool,
        Some(&admin.id),
        &admin.username,
        "settings.s3.clear",
        None,
        None,
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}
