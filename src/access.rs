use sqlx::SqlitePool;

use crate::error::ApiError;

pub fn valid_name(raw: &str) -> Result<String, ApiError> {
    let name = raw.trim();
    if name.is_empty()
        || name.len() > 255
        || name == "."
        || name == ".."
        || name.contains(['/', '\\'])
    {
        return Err(ApiError::BadRequest("Invalid name"));
    }
    Ok(name.to_string())
}

pub async fn folder_access(
    pool: &SqlitePool,
    user_id: &str,
    folder_id: &str,
) -> Result<bool, ApiError> {
    let ok: bool = sqlx::query_scalar(
        "WITH RECURSIVE up(id, parent_id, owner_id) AS (
            SELECT id, parent_id, owner_id FROM folders WHERE id = ?1
            UNION ALL
            SELECT f.id, f.parent_id, f.owner_id FROM folders f JOIN up ON f.id = up.parent_id
        )
        SELECT EXISTS(
            SELECT 1 FROM up
            WHERE owner_id = ?2
               OR id IN (SELECT folder_id FROM folder_shares WHERE user_id = ?2)
        )",
    )
    .bind(folder_id)
    .bind(user_id)
    .fetch_one(pool)
    .await?;
    Ok(ok)
}

pub async fn file_access(
    pool: &SqlitePool,
    user_id: &str,
    file_id: &str,
) -> Result<bool, ApiError> {
    let row: Option<(String, Option<String>)> =
        sqlx::query_as("SELECT owner_id, folder_id FROM files WHERE id = ?")
            .bind(file_id)
            .fetch_optional(pool)
            .await?;

    let Some((owner_id, folder_id)) = row else {
        return Ok(false);
    };

    if owner_id == user_id {
        return Ok(true);
    }

    let shared: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM file_shares WHERE file_id = ? AND user_id = ?)",
    )
    .bind(file_id)
    .bind(user_id)
    .fetch_one(pool)
    .await?;

    if shared {
        return Ok(true);
    }

    match folder_id {
        Some(f) => folder_access(pool, user_id, &f).await,
        None => Ok(false),
    }
}

pub async fn require_folder_owner(
    pool: &SqlitePool,
    user_id: &str,
    folder_id: &str,
) -> Result<(), ApiError> {
    let ok: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM folders WHERE id = ? AND owner_id = ?)")
            .bind(folder_id)
            .bind(user_id)
            .fetch_one(pool)
            .await?;
    if ok { Ok(()) } else { Err(ApiError::NotFound) }
}

pub async fn folder_label(pool: &SqlitePool, folder_id: Option<&str>) -> Result<String, ApiError> {
    match folder_id {
        None => Ok("My files".to_string()),
        Some(id) => {
            let name: Option<String> = sqlx::query_scalar("SELECT name FROM folders WHERE id = ?")
                .bind(id)
                .fetch_optional(pool)
                .await?;
            Ok(name.unwrap_or_default())
        }
    }
}
