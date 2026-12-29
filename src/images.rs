use std::sync::LazyLock;

use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader,
    codecs::{png::PngDecoder, webp::WebPDecoder},
    imageops::FilterType,
};
use tokio::sync::Semaphore;

const WEBP_MAX_SIDE: u32 = 16383;

static SCALE: LazyLock<u32> = LazyLock::new(|| percent("IMAGE_SCALE", 50));
static QUALITY: LazyLock<u32> = LazyLock::new(|| percent("IMAGE_QUALITY", 50));
static SLOTS: Semaphore = Semaphore::const_new(2);

fn percent(key: &str, default: u32) -> u32 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.trim().trim_end_matches('%').parse().ok())
        .filter(|v| (1..=100).contains(v))
        .unwrap_or(default)
}

pub struct Optimized {
    pub name: String,
    pub mime: &'static str,
    pub size: i64,
}

pub async fn optimize(path: &str, name: &str) -> Option<Optimized> {
    let _slot = SLOTS.acquire().await.ok()?;

    let source = path.to_string();
    let (scale, quality) = (*SCALE, *QUALITY);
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
