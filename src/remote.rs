use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{
        Arc, Mutex,
        atomic::{AtomicI64, Ordering::Relaxed},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use reqwest::{
    Url,
    header::{CONTENT_DISPOSITION, CONTENT_TYPE, LOCATION},
    redirect,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::{
    io::AsyncWriteExt,
    sync::{OwnedSemaphorePermit, Semaphore},
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::{
    AppState,
    access::{require_folder_owner, valid_name},
    activity,
    error::ApiError,
    extract::{AdminUser, AuthUser},
    files::{File, STORAGE_DIR, finish_file, storage_path},
    s3,
};

const PARTIAL_DIR: &str = "data/downloads";
const MAX_REDIRECTS: usize = 5;
const MAX_PENDING_PER_USER: usize = 10;
const DEFAULT_MAX_BYTES: i64 = 10 * 1024 * 1024 * 1024;
const KEEP_FINISHED: Duration = Duration::from_secs(60 * 60);

#[derive(Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Status {
    Queued,
    Downloading,
    Done,
    Failed,
    Cancelled,
}

struct JobState {
    status: Status,
    name: String,
    error: Option<String>,
    file_id: Option<String>,
    finished: Option<Instant>,
}

pub struct Job {
    id: String,
    owner_id: String,
    owner_name: String,
    source: String,
    folder_id: Option<String>,
    created_at: i64,
    cancel: CancellationToken,
    downloaded: AtomicI64,
    total: AtomicI64,
    state: Mutex<JobState>,
    use_s3: bool,
    optimize: bool,
}

#[derive(Serialize)]
pub struct JobView {
    id: String,
    owner_id: String,
    owner_name: String,
    name: String,
    source: String,
    status: Status,
    downloaded: i64,
    total: Option<i64>,
    error: Option<String>,
    file_id: Option<String>,
    folder_id: Option<String>,
    created_at: i64,
    queue_position: Option<usize>,
}

impl Job {
    fn status(&self) -> Status {
        self.state.lock().unwrap().status
    }

    fn is_active(&self) -> bool {
        matches!(self.status(), Status::Queued | Status::Downloading)
    }

    fn set_status(&self, status: Status) {
        self.state.lock().unwrap().status = status;
    }

    fn name(&self) -> String {
        self.state.lock().unwrap().name.clone()
    }

    fn set_name(&self, name: &str) {
        self.state.lock().unwrap().name = name.to_string();
    }

    fn finish(&self, status: Status, error: Option<String>, file_id: Option<String>) {
        let mut s = self.state.lock().unwrap();
        s.status = status;
        s.error = error;
        s.file_id = file_id;
        s.finished = Some(Instant::now());
    }

    fn view(&self) -> JobView {
        let s = self.state.lock().unwrap();
        let total = self.total.load(Relaxed);
        JobView {
            id: self.id.clone(),
            owner_id: self.owner_id.clone(),
            owner_name: self.owner_name.clone(),
            name: s.name.clone(),
            source: self.source.clone(),
            status: s.status,
            downloaded: self.downloaded.load(Relaxed),
            total: (total >= 0).then_some(total),
            error: s.error.clone(),
            file_id: s.file_id.clone(),
            folder_id: self.folder_id.clone(),
            created_at: self.created_at,
            queue_position: None,
        }
    }
}

struct Limit {
    size: usize,
    debt: usize,
}

#[derive(Clone)]
pub struct Downloads {
    jobs: Arc<Mutex<HashMap<String, Arc<Job>>>>,
    slots: Arc<Semaphore>,
    limit: Arc<Mutex<Limit>>,
}

impl Downloads {
    pub async fn start(pool: &SqlitePool) -> anyhow::Result<Self> {
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS download_settings (
                id    INTEGER PRIMARY KEY CHECK (id = 1),
                queue INTEGER NOT NULL DEFAULT 1
            )",
        )
        .execute(pool)
        .await?;
        sqlx::query("INSERT OR IGNORE INTO download_settings (id) VALUES (1)")
            .execute(pool)
            .await?;
        let queue: i64 = sqlx::query_scalar("SELECT queue FROM download_settings WHERE id = 1")
            .fetch_one(pool)
            .await?;
        let size = queue.max(1) as usize;

        Ok(Self {
            jobs: Arc::new(Mutex::new(HashMap::new())),
            slots: Arc::new(Semaphore::new(size)),
            limit: Arc::new(Mutex::new(Limit { size, debt: 0 })),
        })
    }

    fn set_limit(&self, size: usize) {
        let mut limit = self.limit.lock().unwrap();
        if size > limit.size {
            let grow = size - limit.size;
            let repaid = grow.min(limit.debt);
            limit.debt -= repaid;
            self.slots.add_permits(grow - repaid);
        } else {
            let shrink = limit.size - size;
            limit.debt += shrink - self.slots.forget_permits(shrink);
        }
        limit.size = size;
    }

    fn release(&self, permit: OwnedSemaphorePermit) {
        let mut limit = self.limit.lock().unwrap();
        if limit.debt > 0 {
            limit.debt -= 1;
            permit.forget();
        }
    }

    fn insert(&self, job: Arc<Job>) {
        self.jobs.lock().unwrap().insert(job.id.clone(), job);
    }

    fn get(&self, id: &str) -> Option<Arc<Job>> {
        self.jobs.lock().unwrap().get(id).cloned()
    }

    fn remove(&self, id: &str) {
        self.jobs.lock().unwrap().remove(id);
    }

    fn active_for(&self, owner_id: &str) -> usize {
        self.jobs
            .lock()
            .unwrap()
            .values()
            .filter(|j| j.owner_id == owner_id && j.is_active())
            .count()
    }

    fn views(&self, visible: impl Fn(&Job) -> bool) -> Vec<JobView> {
        let mut map = self.jobs.lock().unwrap();
        map.retain(|_, j| {
            let finished = j.state.lock().unwrap().finished;
            finished.is_none_or(|t| t.elapsed() < KEEP_FINISHED)
        });
        let mut queued: Vec<(i64, String)> = map
            .values()
            .filter(|j| j.status() == Status::Queued)
            .map(|j| (j.created_at, j.id.clone()))
            .collect();
        queued.sort();

        let mut views: Vec<JobView> = map
            .values()
            .filter(|j| visible(j))
            .map(|j| {
                let mut v = j.view();
                if v.status == Status::Queued {
                    v.queue_position = queued.iter().position(|(_, id)| *id == j.id).map(|i| i + 1);
                }
                v
            })
            .collect();
        views.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        views
    }
}

pub async fn clear_partials() {
    let _ = tokio::fs::remove_dir_all(PARTIAL_DIR).await;
}

#[derive(Deserialize)]
pub struct StartDownload {
    url: String,
    folder_id: Option<String>,
    name: Option<String>,
    #[serde(default)]
    s3: bool,
    #[serde(default)]
    optimize: bool,
}

pub async fn start(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<StartDownload>,
) -> Result<(StatusCode, Json<JobView>), ApiError> {
    if let Some(folder_id) = &req.folder_id {
        require_folder_owner(&state.pool, &user.id, folder_id).await?;
    }

    if req.s3 {
        s3::require(&state.pool).await?;
    }

    let url = Url::parse(req.url.trim()).map_err(|_| ApiError::BadRequest("Invalid link"))?;
    resolve_public(&url).await?;

    if state.downloads.active_for(&user.id) >= MAX_PENDING_PER_USER {
        return Err(ApiError::Conflict(
            "Too many pending downloads, wait for some to finish",
        ));
    }

    let explicit = req
        .name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .and_then(|n| clean_name(n).ok());

    let initial_name = explicit
        .clone()
        .or_else(|| name_from_url(&url).and_then(|n| clean_name(&n).ok()))
        .unwrap_or_else(|| "download".to_string());

    let job = Arc::new(Job {
        id: Uuid::now_v7().to_string(),
        owner_id: user.id.clone(),
        owner_name: user.username.clone(),
        source: format!("{}{}", url.host_str().unwrap_or("unknown"), url.path()),
        folder_id: req.folder_id.clone(),
        created_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0),
        cancel: CancellationToken::new(),
        downloaded: AtomicI64::new(0),
        total: AtomicI64::new(-1),
        state: Mutex::new(JobState {
            status: Status::Queued,
            name: initial_name,
            error: None,
            file_id: None,
            finished: None,
        }),
        use_s3: req.s3,
        optimize: req.optimize,
    });

    state.downloads.insert(job.clone());

    let view = job.view();
    tokio::spawn(run(state, job, url, explicit));

    Ok((StatusCode::ACCEPTED, Json(view)))
}

pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<Vec<JobView>>, ApiError> {
    let admin = is_admin(&state, &user.id).await?;
    Ok(Json(
        state.downloads.views(|j| admin || j.owner_id == user.id),
    ))
}

pub async fn cancel(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<JobView>, ApiError> {
    let job = visible_job(&state, &user.id, &id).await?;

    if !job.is_active() {
        return Err(ApiError::Conflict("Download already finished"));
    }

    job.cancel.cancel();

    for _ in 0..30 {
        if !job.is_active() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    activity::record(
        &state.pool,
        Some(&user.id),
        &user.username,
        "file.fetch.cancel",
        Some(&job.name()),
        Some(&format!("started by {}", job.owner_name)),
    )
    .await;

    Ok(Json(job.view()))
}

pub async fn dismiss(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let job = visible_job(&state, &user.id, &id).await?;

    if job.is_active() {
        return Err(ApiError::Conflict("Cancel the download first"));
    }

    state.downloads.remove(&id);
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, Deserialize)]
pub struct DownloadSettings {
    queue: usize,
}

pub async fn settings(State(state): State<AppState>, _admin: AdminUser) -> Json<DownloadSettings> {
    let queue = state.downloads.limit.lock().unwrap().size;
    Json(DownloadSettings { queue })
}

pub async fn save_settings(
    State(state): State<AppState>,
    admin: AdminUser,
    Json(req): Json<DownloadSettings>,
) -> Result<StatusCode, ApiError> {
    if !(1..=20).contains(&req.queue) {
        return Err(ApiError::BadRequest("Queue must be 1 to 20"));
    }

    sqlx::query("UPDATE download_settings SET queue = ? WHERE id = 1")
        .bind(req.queue as i64)
        .execute(&state.pool)
        .await?;
    state.downloads.set_limit(req.queue);

    let detail = format!("{} downloads at once", req.queue);
    activity::record(
        &state.pool,
        Some(&admin.id),
        &admin.username,
        "settings.downloads",
        None,
        Some(&detail),
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

async fn is_admin(state: &AppState, user_id: &str) -> Result<bool, ApiError> {
    let role: Option<String> = sqlx::query_scalar("SELECT role FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_optional(&state.pool)
        .await?;
    Ok(role.as_deref() == Some("admin"))
}

async fn visible_job(state: &AppState, user_id: &str, id: &str) -> Result<Arc<Job>, ApiError> {
    let job = state.downloads.get(id).ok_or(ApiError::NotFound)?;
    if job.owner_id != user_id && !is_admin(state, user_id).await? {
        return Err(ApiError::NotFound);
    }
    Ok(job)
}

async fn run(state: AppState, job: Arc<Job>, url: Url, explicit: Option<String>) {
    let host = url.host_str().unwrap_or("unknown").to_string();

    let permit = tokio::select! {
        p = state.downloads.slots.clone().acquire_owned() => match p {
            Ok(p) => p,
            Err(_) => {
                job.finish(Status::Failed, Some("Download queue unavailable".to_string()), None);
                return;
            }
        },
        _ = job.cancel.cancelled() => {
            job.finish(Status::Cancelled, None, None);
            return;
        }
    };
    job.set_status(Status::Downloading);

    match transfer(&state, &job, url, explicit).await {
        Ok(Outcome::Done(file)) => {
            job.downloaded.store(file.size, Relaxed);
            job.total.store(file.size, Relaxed);
            job.set_name(&file.name);
            job.finish(Status::Done, None, Some(file.id.clone()));

            activity::record(
                &state.pool,
                Some(&job.owner_id),
                &job.owner_name,
                "file.fetch",
                Some(&file.name),
                Some(&format!("from {host}")),
            )
            .await;
        }
        Ok(Outcome::Cancelled) => job.finish(Status::Cancelled, None, None),
        Err(e) => job.finish(Status::Failed, Some(error_message(&e)), None),
    }

    state.downloads.release(permit);
}

enum Outcome {
    Done(File),
    Cancelled,
}

async fn transfer(
    state: &AppState,
    job: &Arc<Job>,
    url: Url,
    explicit: Option<String>,
) -> Result<Outcome, ApiError> {
    let mut resp = tokio::select! {
        r = fetch(url) => r?,
        _ = job.cancel.cancelled() => return Ok(Outcome::Cancelled),
    };

    let max = max_bytes();
    if let Some(len) = resp.content_length() {
        if len as i64 > max {
            return Err(ApiError::BadRequest("File is too large"));
        }
        job.total.store(len as i64, Relaxed);
    }

    let raw_name = explicit
        .or_else(|| {
            resp.headers()
                .get(CONTENT_DISPOSITION)
                .and_then(|v| v.to_str().ok())
                .and_then(disposition_name)
        })
        .or_else(|| name_from_url(resp.url()))
        .unwrap_or_default();
    let name = clean_name(&raw_name)?;
    job.set_name(&name);

    let mut mime = resp
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "application/octet-stream".to_string());
    if mime == "application/octet-stream" {
        mime = mime_guess::from_path(&name)
            .first_or_octet_stream()
            .to_string();
    }

    tokio::fs::create_dir_all(PARTIAL_DIR).await?;
    tokio::fs::create_dir_all(STORAGE_DIR).await?;
    let part = format!("{PARTIAL_DIR}/{}.part", job.id);
    let mut out = tokio::fs::File::create(&part).await?;

    let result: Result<Option<i64>, ApiError> = async {
        let mut size: i64 = 0;
        loop {
            let chunk = tokio::select! {
                c = resp.chunk() => c.map_err(|_| ApiError::BadRequest("Download interrupted"))?,
                _ = job.cancel.cancelled() => return Ok(None),
            };
            let Some(chunk) = chunk else { break };

            size += chunk.len() as i64;
            if size > max {
                return Err(ApiError::BadRequest("File is too large"));
            }
            out.write_all(&chunk).await?;
            job.downloaded.store(size, Relaxed);
        }
        out.flush().await?;
        Ok(Some(size))
    }
    .await;
    drop(out);

    match result {
        Ok(Some(size)) => {
            if let Err(e) = tokio::fs::rename(&part, storage_path(&job.id)).await {
                let _ = tokio::fs::remove_file(&part).await;
                return Err(e.into());
            }
            let file = finish_file(
                state,
                &job.owner_id,
                job.folder_id.as_deref(),
                &job.id,
                &name,
                &mime,
                size,
                job.use_s3,
                job.optimize,
            )
            .await?;
            Ok(Outcome::Done(file))
        }
        Ok(None) => {
            let _ = tokio::fs::remove_file(&part).await;
            Ok(Outcome::Cancelled)
        }
        Err(e) => {
            let _ = tokio::fs::remove_file(&part).await;
            Err(e)
        }
    }
}

fn error_message(e: &ApiError) -> String {
    match e {
        ApiError::BadRequest(m) => m.to_string(),
        _ => "Download failed".to_string(),
    }
}

fn clean_name(raw: &str) -> Result<String, ApiError> {
    let raw = raw.rsplit(['/', '\\']).next().unwrap_or("").trim();
    valid_name(raw)
        .or_else(|_| valid_name("download"))
        .map(|n| n.to_string())
}

fn name_from_url(url: &Url) -> Option<String> {
    let seg = url.path_segments()?.next_back()?;
    if seg.is_empty() {
        return None;
    }
    Some(
        urlencoding::decode(seg)
            .map(|d| d.into_owned())
            .unwrap_or_else(|_| seg.to_string()),
    )
}

async fn fetch(mut url: Url) -> Result<reqwest::Response, ApiError> {
    for _ in 0..=MAX_REDIRECTS {
        let (host, addr) = resolve_public(&url).await?;

        let client = reqwest::Client::builder()
            .redirect(redirect::Policy::none())
            .resolve(&host, addr)
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(30))
            .user_agent("cooldsync")
            .build()
            .map_err(|_| ApiError::BadRequest("Could not fetch link"))?;

        let resp = client
            .get(url.clone())
            .send()
            .await
            .map_err(|_| ApiError::BadRequest("Could not reach link"))?;

        if resp.status().is_redirection() {
            let location = resp
                .headers()
                .get(LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or(ApiError::BadRequest("Invalid redirect"))?;
            url = url
                .join(location)
                .map_err(|_| ApiError::BadRequest("Invalid redirect"))?;
            continue;
        }

        if !resp.status().is_success() {
            return Err(ApiError::BadRequest(
                "The remote server refused the request",
            ));
        }

        return Ok(resp);
    }

    Err(ApiError::BadRequest("Too many redirects"))
}

async fn resolve_public(url: &Url) -> Result<(String, SocketAddr), ApiError> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(ApiError::BadRequest(
            "Only http and https links are supported",
        ));
    }

    let host = url
        .host_str()
        .ok_or(ApiError::BadRequest("Invalid link"))?
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_string();
    let port = url
        .port_or_known_default()
        .ok_or(ApiError::BadRequest("Invalid link"))?;

    let addrs: Vec<SocketAddr> = match host.parse::<IpAddr>() {
        Ok(ip) => vec![SocketAddr::new(ip, port)],
        Err(_) => tokio::net::lookup_host((host.as_str(), port))
            .await
            .map_err(|_| ApiError::BadRequest("Could not resolve link"))?
            .collect(),
    };

    if addrs.is_empty() || addrs.iter().any(|a| !is_public(a.ip())) {
        return Err(ApiError::BadRequest("This address is not allowed"));
    }

    Ok((host, addrs[0]))
}

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_public_v4(v4);
            }
            let s = v6.segments();
            if s[0] == 0x64 && s[1] == 0xff9b && s[2..6].iter().all(|&x| x == 0) {
                let v4 =
                    Ipv4Addr::new((s[6] >> 8) as u8, s[6] as u8, (s[7] >> 8) as u8, s[7] as u8);
                return is_public_v4(v4);
            }
            !(v6.is_unspecified()
                || v6.is_loopback()
                || v6.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00
                || (s[0] & 0xffc0) == 0xfe80
                || (s[0] == 0x2001 && s[1] == 0x0db8))
        }
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        || o[0] == 0
        || (o[0] == 100 && (o[1] & 0xc0) == 64)
        || (o[0] == 192 && o[1] == 0 && o[2] == 0)
        || (o[0] == 198 && (o[1] & 0xfe) == 18)
        || o[0] >= 240)
}

fn disposition_name(value: &str) -> Option<String> {
    let lower = value.to_ascii_lowercase();
    if let Some(i) = lower.find("filename*=") {
        let rest = value[i + 10..].split(';').next()?.trim();
        let encoded = rest.splitn(3, '\'').nth(2)?;
        return urlencoding::decode(encoded).ok().map(|s| s.into_owned());
    }
    let i = lower.find("filename=")?;
    let rest = value[i + 9..].split(';').next()?.trim().trim_matches('"');
    Some(rest.to_string())
}

fn max_bytes() -> i64 {
    std::env::var("MAX_REMOTE_BYTES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(DEFAULT_MAX_BYTES)
}
