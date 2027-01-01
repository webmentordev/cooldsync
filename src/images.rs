use axum::{Json, extract::State, http::StatusCode};
use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader,
    codecs::{png::PngDecoder, webp::WebPDecoder},
    imageops::FilterType,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::sync::Semaphore;

use crate::{AppState, activity, error::ApiError, extract::AdminUser};

const WEBP_MAX_SIDE: u32 = 16383;

static SLOTS: Semaphore = Semaphore::const_new(2);

#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct ImageSettings {
    scale: u32,
    quality: u32,
}

pub async fn init(pool: &SqlitePool) -> anyhow::Result<()> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS image_settings (
            id      INTEGER PRIMARY KEY CHECK (id = 1),
            scale   INTEGER NOT NULL DEFAULT 50,
            quality INTEGER NOT NULL DEFAULT 50
        )",
    )
    .execute(pool)
    .await?;
    sqlx::query("INSERT OR IGNORE INTO image_settings (id) VALUES (1)")
        .execute(pool)
        .await?;
    Ok(())
}

async fn load(pool: &SqlitePool) -> Result<ImageSettings, sqlx::Error> {
    sqlx::query_as("SELECT scale, quality FROM image_settings WHERE id = 1")
        .fetch_one(pool)
        .await
}

pub async fn settings(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Result<Json<ImageSettings>, ApiError> {
    Ok(Json(load(&state.pool).await?))
}

pub async fn save_settings(
    State(state): State<AppState>,
    admin: AdminUser,
    Json(req): Json<ImageSettings>,
) -> Result<StatusCode, ApiError> {
    let valid = 1..=100;
    if !valid.contains(&req.scale) || !valid.contains(&req.quality) {
        return Err(ApiError::BadRequest("Scale and quality must be 1 to 100"));
    }

    sqlx::query("UPDATE image_settings SET scale = ?, quality = ? WHERE id = 1")
        .bind(req.scale)
        .bind(req.quality)
        .execute(&state.pool)
        .await?;

    let detail = format!("scale {}%, quality {}", req.scale, req.quality);
    activity::record(
        &state.pool,
        Some(&admin.id),
        &admin.username,
        "settings.images",
        None,
        Some(&detail),
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

pub struct Optimized {
    pub name: String,
    pub mime: &'static str,
    pub size: i64,
}

pub async fn optimize(pool: &SqlitePool, path: &str, name: &str) -> Option<Optimized> {
    let _slot = SLOTS.acquire().await.ok()?;

    let source = path.to_string();
    let ImageSettings { scale, quality } = load(pool).await.ok()?;
    let data = tokio::task::spawn_blocking(move || convert(&source, scale, quality))
        .await
        .ok()??;

    let tmp = format!("{path}.tmp");
    let replaced = async {
        tokio::fs::write(&tmp, &data).await?;
        tokio::fs::rename(&tmp, path).await
    }
    .await;

    if let Err(e) = replaced {
        eprintln!("image optimization failed for {name}: {e}");
        let _ = tokio::fs::remove_file(&tmp).await;
        return None;
    }

    Some(Optimized {
        name: webp_name(name),
        mime: "image/webp",
        size: data.len() as i64,
    })
}

fn convert(path: &str, scale: u32, quality: u32) -> Option<Vec<u8>> {
    let reader = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let format = reader.format()?;
    if !matches!(
        format,
        ImageFormat::Jpeg
            | ImageFormat::Png
            | ImageFormat::WebP
            | ImageFormat::Bmp
            | ImageFormat::Tiff
    ) || is_animated(path, format)?
    {
        return None;
    }

    let mut decoder = reader.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > 50_000_000 {
        return None;
    }
    let orientation = decoder.orientation().ok()?;
    let mut img = DynamicImage::from_decoder(decoder).ok()?;
    img.apply_orientation(orientation);

    let side = |v: u32| (u64::from(v) * u64::from(scale) / 100).max(1) as u32;
    let (width, height) = (side(img.width()), side(img.height()));
    if width > WEBP_MAX_SIDE || height > WEBP_MAX_SIDE {
        return None;
    }
    if scale < 100 {
        img = img.resize_exact(width, height, FilterType::Lanczos3);
    }

    let data = if img.color().has_alpha() {
        let pixels = img.into_rgba8();
        webp::Encoder::from_rgba(&pixels, width, height)
            .encode_simple(false, quality as f32)
            .ok()?
            .to_vec()
    } else {
        let pixels = img.into_rgb8();
        webp::Encoder::from_rgb(&pixels, width, height)
            .encode_simple(false, quality as f32)
            .ok()?
            .to_vec()
    };

    let original = std::fs::metadata(path).ok()?.len();
    ((data.len() as u64) < original).then_some(data)
}

fn is_animated(path: &str, format: ImageFormat) -> Option<bool> {
    let open = || std::fs::File::open(path).ok().map(std::io::BufReader::new);
    match format {
        ImageFormat::Png => PngDecoder::new(open()?).ok()?.is_apng().ok(),
        ImageFormat::WebP => Some(WebPDecoder::new(open()?).ok()?.has_animation()),
        _ => Some(false),
    }
}

fn webp_name(name: &str) -> String {
    let stem = match name.rfind('.') {
        Some(i) if i > 0 => &name[..i],
        _ => name,
    };
    format!("{stem}.webp")
}
