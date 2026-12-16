use axum::{
    Json,
    extract::{Query, State},
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::{AppState, error::ApiError, extract::AdminUser};

pub async fn record(
    pool: &SqlitePool,
    user_id: Option<&str>,
    username: &str,
    action: &str,
    target: Option<&str>,
    detail: Option<&str>,
) {
    let result = sqlx::query(
        "INSERT INTO activity_logs (user_id, username, action, target, detail) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(user_id)
    .bind(username)
    .bind(action)
    .bind(target)
    .bind(detail)
    .execute(pool)
    .await;

    if let Err(e) = result {
        eprintln!("activity log error: {e}");
    }
}

#[derive(Serialize, sqlx::FromRow)]
pub struct LogEntry {
    id: i64,
    user_id: Option<String>,
    username: String,
    action: String,
    target: Option<String>,
    detail: Option<String>,
    created_at: String,
}

#[derive(Serialize)]
pub struct LogPage {
    items: Vec<LogEntry>,
    next_before: Option<i64>,
}

#[derive(Deserialize)]
pub struct LogQuery {
    before: Option<i64>,
    action: Option<String>,
    q: Option<String>,
    limit: Option<i64>,
}

pub async fn list(
    State(state): State<AppState>,
    _admin: AdminUser,
    Query(q): Query<LogQuery>,
) -> Result<Json<LogPage>, ApiError> {
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    let action = q
        .action
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let search = q.q.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());

    let mut items: Vec<LogEntry> = sqlx::query_as(
        "SELECT id, user_id, username, action, target, detail, created_at
         FROM activity_logs
         WHERE (?1 IS NULL OR id < ?1)
           AND (?2 IS NULL OR action LIKE ?2 || '%')
           AND (?3 IS NULL OR username LIKE '%' || ?3 || '%' OR COALESCE(target, '') LIKE '%' || ?3 || '%')
         ORDER BY id DESC
         LIMIT ?4",
    )
    .bind(q.before)
    .bind(&action)
    .bind(&search)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;

    let has_more = items.len() as i64 > limit;
    items.truncate(limit as usize);
    let next_before = if has_more {
        items.last().map(|i| i.id)
    } else {
        None
    };

    Ok(Json(LogPage { items, next_before }))
}
