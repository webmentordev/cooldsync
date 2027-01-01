mod access;
mod activity;
mod auth;
mod autoban;
mod db;
mod error;
mod extract;
mod files;
mod folders;
mod http_logs;
mod images;
mod links;
mod public;
mod remote;
mod s3;
mod shares;
mod tokens;
mod users;

use auth::*;
use db::*;

use anyhow::Result;
use axum::{
    Json, Router,
    extract::DefaultBodyLimit,
    http::{StatusCode, Uri, header},
    middleware,
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post},
};
use serde_json::json;
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};
use std::{net::SocketAddr, str::FromStr};
use tokio::net::TcpListener;

#[derive(Clone)]
struct AppState {
    pool: SqlitePool,
    jwt_secret: String,
    downloads: remote::Downloads,
    http_log: http_logs::HttpLog,
}

use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "ui/.output/public"]
struct Assets;

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(6577);

    let jwt_secret =
        std::env::var("JWT_SECRET").map_err(|_| anyhow::anyhow!("JWT_SECRET must be set"))?;

    let options = SqliteConnectOptions::from_str("sqlite://data.db")?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal);

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    init(&pool).await?;

    links::init(&pool).await?;

    images::init(&pool).await?;

    remote::clear_partials().await;

    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("set-password") => {
            let (Some(email), Some(password)) = (args.get(2), args.get(3)) else {
                return Err(anyhow::anyhow!(
                    "usage: set-password <email> <new_password>"
                ));
            };
            set_password(&pool, email, password).await?;
            println!("Password updated for {email}");
            return Ok(());
        }
        Some("set-email") => {
            let (Some(old), Some(new)) = (args.get(2), args.get(3)) else {
                return Err(anyhow::anyhow!("usage: set-email <old_email> <new_email>"));
            };
            set_email(&pool, old, new).await?;
            println!("Email updated: {old} -> {new}");
            return Ok(());
        }
        Some(command @ ("promote" | "demote")) => {
            let Some(email) = args.get(2) else {
                return Err(anyhow::anyhow!("usage: {command} <email>"));
            };
            let role = if command == "promote" {
                "admin"
            } else {
                "user"
            };
            set_role(&pool, email, role).await?;
            println!("Role updated: {email} is now {role}");
            return Ok(());
        }
        Some("unblock-ip") => {
            let Some(ip) = args.get(2) else {
                return Err(anyhow::anyhow!("usage: unblock-ip <ip>"));
            };
            http_logs::unblock_cli(&pool, ip).await?;
            println!("Unblocked {ip}, restart the server to apply");
            return Ok(());
        }
        _ => {}
    }

    sqlx::query("DELETE FROM activity_logs WHERE created_at < datetime('now', '-90 days')")
        .execute(&pool)
        .await?;

    seed_admin(&pool).await?;

    let http_log = http_logs::HttpLog::start(pool.clone()).await?;

    let state = AppState {
        pool: pool.clone(),
        jwt_secret,
        downloads: remote::Downloads::start(&pool).await?,
        http_log,
    };

    let api = Router::new()
        .route("/me", get(users::me))
        .route("/users", get(users::list).post(users::create))
        .route("/users/{id}/role", patch(users::update_role))
        .route("/browse", get(folders::browse))
        .route("/shared", get(folders::shared))
        .route("/folders", post(folders::create))
        .route(
            "/folders/{id}",
            patch(folders::rename).delete(folders::delete),
        )
        .route("/folders/{id}/move", patch(folders::move_to))
        .route(
            "/files",
            post(files::upload).layer(DefaultBodyLimit::disable()),
        )
        .route("/downloads", get(remote::list).post(remote::start))
        .route("/downloads/{id}", delete(remote::dismiss))
        .route("/downloads/{id}/cancel", post(remote::cancel))
        .route("/files/{id}", patch(files::rename).delete(files::delete))
        .route("/files/{id}/move", patch(files::move_to))
        .route("/files/{id}/download", get(files::download))
        .route("/shares/{kind}/{id}", get(shares::list).post(shares::add))
        .route("/shares/{kind}/{id}/{user_id}", delete(shares::remove))
        .route("/tokens", get(tokens::list).post(tokens::create))
        .route("/tokens/{id}", delete(tokens::delete))
        .route("/logs", get(activity::list))
        .route(
            "/settings/s3",
            get(s3::show).put(s3::save).delete(s3::clear),
        )
        .route("/settings/s3/status", get(s3::status))
        .route("/http-logs", get(http_logs::list))
        .route("/http-logs/stats", get(http_logs::stats))
        .route("/ip-blocks", get(http_logs::blocks).post(http_logs::block))
        .route("/ip-blocks/{ip}", delete(http_logs::unblock))
        .route("/files/{id}/links", get(links::list).post(links::create))
        .route("/files/{id}/links/{link_id}", delete(links::delete))
        .route(
            "/settings/logs",
            get(http_logs::settings).put(http_logs::save_settings),
        )
        .route(
            "/settings/images",
            get(images::settings).put(images::save_settings),
        )
        .route(
            "/settings/links",
            get(links::settings).put(links::save_settings),
        )
        .route(
            "/settings/downloads",
            get(remote::settings).put(remote::save_settings),
        );

    let app = Router::new()
        .route("/health", get(health_check))
        .route("/auth/login", post(login))
        .route("/s/{token}", get(links::open))
        .route(
            "/public/upload",
            post(public::upload).layer(DefaultBodyLimit::disable()),
        )
        .nest("/api", api)
        .fallback(static_handler)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            http_logs::track,
        ))
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listerner = TcpListener::bind(addr).await?;

    println!("🚀 Server is running at http://0.0.0.0:{}", addr.port());

    axum::serve(
        listerner,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    Ok(())
}

async fn static_handler(uri: Uri) -> Response {
    let path = uri.path().trim_matches('/');

    let candidates = [
        if path.is_empty() {
            "index.html".to_string()
        } else {
            path.to_string()
        },
        format!("{path}/index.html"),
        format!("{path}.html"),
    ];

    for candidate in &candidates {
        if let Some(file) = Assets::get(candidate) {
            return file_response(candidate, file.data.into_owned());
        }
    }

    match Assets::get("200.html").or_else(|| Assets::get("index.html")) {
        Some(file) => file_response("index.html", file.data.into_owned()),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

fn file_response(path: &str, data: Vec<u8>) -> Response {
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let cache = if path.starts_with("_nuxt/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };

    (
        [
            (header::CONTENT_TYPE, mime.as_ref().to_string()),
            (header::CACHE_CONTROL, cache.to_string()),
        ],
        data,
    )
        .into_response()
}

async fn health_check() -> impl IntoResponse {
    (StatusCode::OK, Json(json!({"message": "Server is up!"})))
}
