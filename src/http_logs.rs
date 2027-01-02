use std::{
    collections::HashSet,
    net::{IpAddr, SocketAddr},
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, AtomicI64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use axum::{
    Json,
    extract::{ConnectInfo, Path, Query, Request, State},
    http::{HeaderMap, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use jsonwebtoken::{DecodingKey, Validation, decode};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::sync::mpsc;

use crate::{
    AppState, activity, auth::Claims, autoban::AutoBan, error::ApiError, extract::AdminUser,
    tokens::hash_token,
};

const PAGE_SIZE: i64 = 50;
const QUEUE_SIZE: usize = 10_000;

struct Entry {
    ip: String,
    method: String,
    path: String,
    status: u16,
    duration_ms: i64,
    user_agent: Option<String>,
    referer: Option<String>,
    user_id: Option<String>,
    token_hash: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Network {
    addr: IpAddr,
    prefix: u8,
}

impl Network {
    fn parse(raw: &str) -> Option<Self> {
        let (addr, prefix) = match raw.trim().split_once('/') {
            Some((addr, prefix)) => (addr, Some(prefix.parse::<u8>().ok()?)),
            None => (raw.trim(), None),
        };
        let parsed: IpAddr = addr.parse().ok()?;
        let addr = parsed.to_canonical();
        let mapped = parsed.is_ipv6() && addr.is_ipv4();
        let max = if addr.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            Some(p) if mapped => p.checked_sub(96)?,
            Some(p) => p,
            None => max,
        };

        (prefix <= max).then(|| Self {
            addr: mask(addr, prefix),
            prefix,
        })
    }

    fn contains(&self, ip: IpAddr) -> bool {
        ip.is_ipv4() == self.addr.is_ipv4() && mask(ip, self.prefix) == self.addr
    }

    fn is_too_wide(&self) -> bool {
        self.prefix < if self.addr.is_ipv4() { 16 } else { 48 }
    }
}

impl std::fmt::Display for Network {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let max = if self.addr.is_ipv4() { 32 } else { 128 };
        if self.prefix == max {
            write!(f, "{}", self.addr)
        } else {
            write!(f, "{}/{}", self.addr, self.prefix)
        }
    }
}

fn mask(ip: IpAddr, prefix: u8) -> IpAddr {
    match ip {
        IpAddr::V4(v4) => {
            let bits = u32::MAX.checked_shl(32 - u32::from(prefix)).unwrap_or(0);
            IpAddr::V4((u32::from(v4) & bits).into())
        }
        IpAddr::V6(v6) => {
            let bits = u128::MAX.checked_shl(128 - u32::from(prefix)).unwrap_or(0);
            IpAddr::V6((u128::from(v6) & bits).into())
        }
    }
}

#[derive(Clone)]
pub struct HttpLog {
    tx: mpsc::Sender<Entry>,
    blocked: Arc<RwLock<HashSet<Network>>>,
    trust_proxy: bool,
    autoban: AutoBan,
    auto_ban: Arc<AtomicBool>,
    retention_days: Arc<AtomicI64>,
}

pub async fn init(pool: &SqlitePool) -> anyhow::Result<()> {
    let statements = [
        "CREATE TABLE IF NOT EXISTS http_logs (
            id          INTEGER PRIMARY KEY AUTOINCREMENT,
            ip          TEXT NOT NULL,
            method      TEXT NOT NULL,
            path        TEXT NOT NULL,
            status      INTEGER NOT NULL,
            duration_ms INTEGER NOT NULL,
            user_agent  TEXT,
            referer     TEXT,
            username    TEXT,
            created_at  TEXT NOT NULL DEFAULT (datetime('now'))
        )",
        "CREATE INDEX IF NOT EXISTS http_logs_created ON http_logs (created_at)",
        "CREATE INDEX IF NOT EXISTS http_logs_ip ON http_logs (ip)",
        "CREATE TABLE IF NOT EXISTS ip_blocks (
            ip         TEXT PRIMARY KEY NOT NULL,
            reason     TEXT,
            created_by TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
        "CREATE TABLE IF NOT EXISTS log_settings (
            id             INTEGER PRIMARY KEY CHECK (id = 1),
            auto_ban       INTEGER NOT NULL DEFAULT 0,
            retention_days INTEGER NOT NULL DEFAULT 10
        )",
        "INSERT OR IGNORE INTO log_settings (id) VALUES (1)",
    ];

    for sql in statements {
        sqlx::query(sql).execute(pool).await?;
    }

    Ok(())
}

pub async fn unblock_cli(pool: &SqlitePool, ip: &str) -> anyhow::Result<()> {
    init(pool).await?;
    let network = Network::parse(ip).ok_or_else(|| anyhow::anyhow!("invalid IP or subnet"))?;
    sqlx::query("DELETE FROM ip_blocks WHERE ip = ?")
        .bind(network.to_string())
        .execute(pool)
        .await?;
    Ok(())
}

impl HttpLog {
    pub async fn start(pool: SqlitePool) -> anyhow::Result<Self> {
        init(&pool).await?;

        let stored: Vec<String> = sqlx::query_scalar("SELECT ip FROM ip_blocks")
            .fetch_all(&pool)
            .await?;
        let blocked = stored.iter().filter_map(|ip| Network::parse(ip)).collect();

        let autoban = AutoBan::start(&pool).await?;

        let (auto_ban, days): (bool, i64) =
            sqlx::query_as("SELECT auto_ban, retention_days FROM log_settings WHERE id = 1")
                .fetch_one(&pool)
                .await?;
        let retention_days = Arc::new(AtomicI64::new(days));

        let (tx, rx) = mpsc::channel(QUEUE_SIZE);
        tokio::spawn(write(pool, rx, retention_days.clone()));

        Ok(Self {
            tx,
            blocked: Arc::new(RwLock::new(blocked)),
            trust_proxy: std::env::var("TRUST_PROXY").is_ok_and(|v| v == "1"),
            autoban,
            auto_ban: Arc::new(AtomicBool::new(auto_ban)),
            retention_days,
        })
    }

    fn client_ip(&self, headers: &HeaderMap, peer: SocketAddr) -> IpAddr {
        let forwarded = self
            .trust_proxy
            .then(|| headers.get_all("x-forwarded-for").iter().next_back())
            .flatten()
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit(',').next())
            .and_then(|v| v.trim().parse::<IpAddr>().ok());

        forwarded.unwrap_or(peer.ip()).to_canonical()
    }

    fn is_blocked(&self, ip: IpAddr) -> bool {
        self.blocked.read().unwrap().iter().any(|n| n.contains(ip))
    }

    async fn auto_block(&self, pool: &SqlitePool, ip: IpAddr, path: &str) {
        let Some(network) = Network::parse(&ip.to_string()) else {
            return;
        };
        if !self.blocked.write().unwrap().insert(network) {
            return;
        }

        let reason = format!("auto: {path}");
        let saved = sqlx::query(
            "INSERT OR IGNORE INTO ip_blocks (ip, reason, created_by) VALUES (?, ?, 'auto')",
        )
        .bind(network.to_string())
        .bind(&reason)
        .execute(pool)
        .await;
        if let Err(e) = saved {
            eprintln!("auto block error: {e}");
            return;
        }

        activity::record(
            pool,
            None,
            "system",
            "ip.block",
            Some(&network.to_string()),
            Some(&reason),
        )
        .await;
    }
}

async fn write(pool: SqlitePool, mut rx: mpsc::Receiver<Entry>, retention_days: Arc<AtomicI64>) {
    let mut cleanup = tokio::time::interval(Duration::from_secs(60 * 60));
    let mut batch = Vec::new();

    loop {
        tokio::select! {
            count = rx.recv_many(&mut batch, 200) => {
                if count == 0 {
                    break;
                }
                if let Err(e) = insert(&pool, &batch).await {
                    eprintln!("http log error: {e}");
                }
                batch.clear();
            }
            _ = cleanup.tick() => {
                if let Err(e) = delete_old(&pool, retention_days.load(Relaxed)).await {
                    eprintln!("http log cleanup error: {e}");
                }
            }
        }
    }
}

async fn delete_old(pool: &SqlitePool, days: i64) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM http_logs WHERE created_at < datetime('now', '-' || ? || ' days')")
        .bind(days)
        .execute(pool)
        .await?;
    Ok(())
}

async fn insert(pool: &SqlitePool, batch: &[Entry]) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;

    for e in batch {
        sqlx::query(
            "INSERT INTO http_logs
                (ip, method, path, status, duration_ms, user_agent, referer, username)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, (
                SELECT username FROM users
                WHERE id = ?8 OR id = (SELECT owner_id FROM api_tokens WHERE token_hash = ?9)
             ))",
        )
        .bind(&e.ip)
        .bind(&e.method)
        .bind(&e.path)
        .bind(e.status)
        .bind(e.duration_ms)
        .bind(&e.user_agent)
        .bind(&e.referer)
        .bind(&e.user_id)
        .bind(&e.token_hash)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await
}

fn header_text(headers: &HeaderMap, name: header::HeaderName) -> Option<String> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.chars().take(300).collect())
}

fn is_noise(method: &Method, path: &str, status: StatusCode) -> bool {
    let routine = path.starts_with("/_nuxt/")
        || path == "/health"
        || path == "/api/downloads"
        || path.starts_with("/api/http-logs");

    method == Method::GET && routine && status.as_u16() < 400
}

pub async fn track(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    let started = Instant::now();
    let ip = state.http_log.client_ip(req.headers(), peer);
    if state.http_log.is_blocked(ip) {
        return (StatusCode::FORBIDDEN, "Forbidden").into_response();
    }

    let method = req.method().clone();
    let path: String = if req.uri().path().starts_with("/s/") {
        "/s/[hidden]".to_string()
    } else {
        req.uri().path().chars().take(500).collect()
    };
    let user_agent = header_text(req.headers(), header::USER_AGENT);
    let referer = header_text(req.headers(), header::REFERER)
        .map(|r| r.split(['?', '#']).next().unwrap_or_default().to_string());

    let bearer = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    let user_id = bearer.and_then(|token| {
        decode::<Claims>(
            token,
            &DecodingKey::from_secret(state.jwt_secret.as_bytes()),
            &Validation::default(),
        )
        .ok()
        .map(|data| data.claims.sub)
    });
    let token_hash = bearer.filter(|_| user_id.is_none()).map(hash_token);

    let banned = state.http_log.auto_ban.load(Relaxed)
        && user_id.is_none()
        && state.http_log.autoban.should_block(ip, req.uri().path());
    let response = if banned {
        state.http_log.auto_block(&state.pool, ip, &path).await;
        (StatusCode::FORBIDDEN, "Forbidden").into_response()
    } else {
        next.run(req).await
    };

    let signed_in = user_id.is_some()
        || (response.status().is_success()
            && (path == "/auth/login" || (path == "/public/upload" && token_hash.is_some())));
    if signed_in {
        state.http_log.autoban.trust(&state.pool, ip).await;
    }

    if !is_noise(&method, &path, response.status()) {
        let _ = state.http_log.tx.try_send(Entry {
            ip: ip.to_string(),
            method: method.to_string(),
            path,
            status: response.status().as_u16(),
            duration_ms: started.elapsed().as_millis() as i64,
            user_agent,
            referer,
            user_id,
            token_hash,
        });
    }

    response
}

#[derive(Deserialize)]
pub struct LogQuery {
    page: Option<u32>,
    ip: Option<String>,
    #[serde(default)]
    errors: bool,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct LogRow {
    id: i64,
    ip: String,
    method: String,
    path: String,
    status: i64,
    duration_ms: i64,
    user_agent: Option<String>,
    referer: Option<String>,
    username: Option<String>,
    created_at: String,
}

#[derive(Serialize)]
pub struct LogPage {
    rows: Vec<LogRow>,
    total: i64,
    page_size: i64,
}

pub async fn list(
    State(state): State<AppState>,
    _admin: AdminUser,
    Query(q): Query<LogQuery>,
) -> Result<Json<LogPage>, ApiError> {
    let ip = q.ip.as_deref().map(str::trim).filter(|v| !v.is_empty());
    let offset = i64::from(q.page.unwrap_or(1).max(1) - 1) * PAGE_SIZE;

    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM http_logs
         WHERE (?1 IS NULL OR ip = ?1) AND (?2 = 0 OR status >= 400)",
    )
    .bind(ip)
    .bind(q.errors)
    .fetch_one(&state.pool)
    .await?;

    let rows = sqlx::query_as(
        "SELECT * FROM http_logs
         WHERE (?1 IS NULL OR ip = ?1) AND (?2 = 0 OR status >= 400)
         ORDER BY id DESC LIMIT ?3 OFFSET ?4",
    )
    .bind(ip)
    .bind(q.errors)
    .bind(PAGE_SIZE)
    .bind(offset)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(LogPage {
        rows,
        total,
        page_size: PAGE_SIZE,
    }))
}

#[derive(Deserialize)]
pub struct StatsQuery {
    #[serde(default)]
    hourly: bool,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Bucket {
    bucket: String,
    requests: i64,
    visitors: i64,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Visitor {
    ip: String,
    requests: i64,
    errors: i64,
    users: Option<String>,
    last_seen: String,
    #[sqlx(default)]
    blocked: bool,
}

#[derive(Serialize)]
pub struct Stats {
    buckets: Vec<Bucket>,
    visitors: Vec<Visitor>,
}

pub async fn stats(
    State(state): State<AppState>,
    _admin: AdminUser,
    Query(q): Query<StatsQuery>,
) -> Result<Json<Stats>, ApiError> {
    let (format, since) = if q.hourly {
        ("%Y-%m-%d %H", "-24 hours".to_string())
    } else {
        let days = state.http_log.retention_days.load(Relaxed);
        ("%Y-%m-%d", format!("-{days} days"))
    };

    let buckets = sqlx::query_as(
        "SELECT strftime(?1, created_at) AS bucket,
                COUNT(*) AS requests,
                COUNT(DISTINCT ip) AS visitors
         FROM http_logs WHERE created_at >= datetime('now', ?2)
         GROUP BY bucket ORDER BY bucket",
    )
    .bind(format)
    .bind(&since)
    .fetch_all(&state.pool)
    .await?;

    let mut visitors: Vec<Visitor> = sqlx::query_as(
        "SELECT ip,
                COUNT(*) AS requests,
                SUM(status >= 400) AS errors,
                group_concat(DISTINCT username) AS users,
                MAX(created_at) AS last_seen
         FROM http_logs WHERE created_at >= datetime('now', ?1)
         GROUP BY ip ORDER BY requests DESC LIMIT 100",
    )
    .bind(&since)
    .fetch_all(&state.pool)
    .await?;

    for v in &mut visitors {
        v.blocked = v.ip.parse().is_ok_and(|ip| state.http_log.is_blocked(ip));
    }

    Ok(Json(Stats { buckets, visitors }))
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Block {
    ip: String,
    reason: Option<String>,
    created_by: String,
    created_at: String,
}

#[derive(Deserialize)]
pub struct CreateBlock {
    ip: String,
    reason: Option<String>,
}

fn parse_network(raw: &str) -> Result<Network, ApiError> {
    Network::parse(raw).ok_or(ApiError::BadRequest("Invalid IP address or subnet"))
}

pub async fn blocks(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Result<Json<Vec<Block>>, ApiError> {
    let blocks = sqlx::query_as("SELECT * FROM ip_blocks ORDER BY created_at DESC")
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(blocks))
}

pub async fn block(
    State(state): State<AppState>,
    admin: AdminUser,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<CreateBlock>,
) -> Result<StatusCode, ApiError> {
    let network = parse_network(&req.ip)?;

    if network.is_too_wide() {
        return Err(ApiError::BadRequest(
            "Range is too wide, use /16 or narrower for IPv4 and /48 or narrower for IPv6",
        ));
    }
    if network.contains(state.http_log.client_ip(&headers, peer)) {
        return Err(ApiError::BadRequest("You cannot block your own IP address"));
    }

    sqlx::query("INSERT OR IGNORE INTO ip_blocks (ip, reason, created_by) VALUES (?, ?, ?)")
        .bind(network.to_string())
        .bind(
            req.reason
                .as_deref()
                .map(str::trim)
                .filter(|r| !r.is_empty()),
        )
        .bind(&admin.username)
        .execute(&state.pool)
        .await?;

    state.http_log.blocked.write().unwrap().insert(network);

    activity::record(
        &state.pool,
        Some(&admin.id),
        &admin.username,
        "ip.block",
        Some(&network.to_string()),
        None,
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn unblock(
    State(state): State<AppState>,
    admin: AdminUser,
    Path(raw): Path<String>,
) -> Result<StatusCode, ApiError> {
    let network = parse_network(&raw)?;

    sqlx::query("DELETE FROM ip_blocks WHERE ip = ?")
        .bind(network.to_string())
        .execute(&state.pool)
        .await?;

    state.http_log.blocked.write().unwrap().remove(&network);

    activity::record(
        &state.pool,
        Some(&admin.id),
        &admin.username,
        "ip.unblock",
        Some(&network.to_string()),
        None,
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, Deserialize)]
pub struct LogSettings {
    auto_ban: bool,
    retention_days: i64,
}

pub async fn settings(State(state): State<AppState>, _admin: AdminUser) -> Json<LogSettings> {
    Json(LogSettings {
        auto_ban: state.http_log.auto_ban.load(Relaxed),
        retention_days: state.http_log.retention_days.load(Relaxed),
    })
}

pub async fn save_settings(
    State(state): State<AppState>,
    admin: AdminUser,
    Json(req): Json<LogSettings>,
) -> Result<StatusCode, ApiError> {
    if !(1..=365).contains(&req.retention_days) {
        return Err(ApiError::BadRequest("Retention must be 1 to 365 days"));
    }

    sqlx::query("UPDATE log_settings SET auto_ban = ?, retention_days = ? WHERE id = 1")
        .bind(req.auto_ban)
        .bind(req.retention_days)
        .execute(&state.pool)
        .await?;

    state.http_log.auto_ban.store(req.auto_ban, Relaxed);
    state
        .http_log
        .retention_days
        .store(req.retention_days, Relaxed);
    delete_old(&state.pool, req.retention_days).await?;

    let detail = format!(
        "auto-ban {}, keep {} days",
        if req.auto_ban { "on" } else { "off" },
        req.retention_days
    );
    activity::record(
        &state.pool,
        Some(&admin.id),
        &admin.username,
        "settings.logs",
        None,
        Some(&detail),
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}
