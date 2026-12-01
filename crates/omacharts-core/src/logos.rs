use crate::types::{AssetClass, MarketInfo};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};
use std::time::{Duration, Instant};

static STREAM_ICONS: OnceLock<RwLock<HashMap<String, String>>> = OnceLock::new();
static FAILED_LOGOS: OnceLock<RwLock<HashMap<String, Instant>>> = OnceLock::new();
const NEGATIVE_CACHE_TTL: Duration = Duration::from_secs(30 * 60);

fn stream_map() -> &'static RwLock<HashMap<String, String>> {
    STREAM_ICONS.get_or_init(|| RwLock::new(HashMap::new()))
}

fn failed_map() -> &'static RwLock<HashMap<String, Instant>> {
    FAILED_LOGOS.get_or_init(|| RwLock::new(HashMap::new()))
}

fn is_negatively_cached(slug: &str) -> bool {
    failed_map()
        .read()
        .ok()
        .and_then(|m| m.get(slug).copied())
        .is_some_and(|at| at.elapsed() < NEGATIVE_CACHE_TTL)
}

fn mark_negative(slug: &str) {
    if let Ok(mut m) = failed_map().write() {
        m.insert(slug.to_string(), Instant::now());
    }
}

/// Registers an official token `image_url` returned directly by a live market data stream
/// (e.g. GeckoTerminal's `?include=base_token` response).
pub fn register_stream_icon_url(market_key_or_base: &str, url: String) {
    let u = url.trim();
    if u.is_empty() || !u.starts_with("http") {
        return;
    }
    let slug = logo_slug(market_key_or_base);
    if let Ok(mut map) = stream_map().write() {
        map.insert(slug, u.to_string());
    }
}

/// Deterministic, cross-platform cache slug shared 1:1 between Rust Desktop, Rust Mobile FFI,
/// Android Compose UI, and the native Android RemoteViews Home Screen Watchlist Widget.
pub fn logo_slug(symbol_or_key: &str) -> String {
    let raw = symbol_or_key
        .rsplit_once(':')
        .map(|(_, s)| s)
        .unwrap_or(symbol_or_key)
        .trim()
        .to_ascii_uppercase();

    if raw == "GC=F" || raw == "XAU" || raw.starts_with("XAU-") || raw == "GOLD" {
        return "gold".into();
    }
    if raw == "SI=F" || raw == "XAG" || raw.starts_with("XAG-") || raw == "SILVER" {
        return "silver".into();
    }
    if raw == "^GSPC" || raw == "SP500" {
        return "spy".into();
    }
    if raw == "^IXIC" || raw == "NAS100" {
        return "qqq".into();
    }

    let base = raw
        .split(['-', '/', '_'])
        .next()
        .unwrap_or(raw.as_str())
        .trim_end_matches("USDT")
        .trim_end_matches("USDC")
        .trim_end_matches("PERP")
        .trim_start_matches('^');

    let mut clean: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if clean == "xbt" || clean == "wbtc" {
        clean = "btc".into();
    } else if clean == "weth" {
        clean = "eth".into();
    }
    if clean.is_empty() {
        "asset".into()
    } else {
        clean
    }
}

/// Default on-disk logo cache directory (`~/.cache/omacharts/logos` on Linux Desktop).
pub fn default_logo_cache_dir() -> PathBuf {
    let base = dirs::cache_dir()
        .or_else(dirs::data_local_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("omacharts").join("logos")
}

/// Logo cache directory co-located next to a given SQLite `db_path` (used on Android).
pub fn logo_cache_dir_for_db(db_path: &Path) -> PathBuf {
    db_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("logos")
}

/// Returns the cached local official logo file if already downloaded on disk.
pub fn cached_logo_path(cache_dir: &Path, symbol_or_key: &str) -> Option<PathBuf> {
    let slug = logo_slug(symbol_or_key);
    let path = cache_dir.join(format!("{slug}.png"));
    if path.is_file() && path.metadata().map(|m| m.len() >= 64).unwrap_or(false) {
        Some(path)
    } else {
        None
    }
}

fn is_valid_raster_image(bytes: &[u8]) -> bool {
    if bytes.len() < 32 {
        return false;
    }
    // PNG
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return true;
    }
    // JPEG
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return true;
    }
    // WebP
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return true;
    }
    false
}

/// Builds prioritized official keyless logo URLs for any market asset.
pub fn candidate_logo_urls(info: &MarketInfo) -> Vec<String> {
    let slug = logo_slug(&info.base_asset);
    let sym_slug = logo_slug(&info.symbol);
    let mut urls = Vec::new();

    if let Ok(map) = stream_map().read() {
        if let Some(u) = map.get(&slug).or_else(|| map.get(&sym_slug)) {
            urls.push(u.clone());
        }
    }

    match info.asset_class {
        AssetClass::Equity | AssetClass::Index => {
            let parqet_sym = sym_slug.to_ascii_uppercase();
            urls.push(format!(
                "https://assets.parqet.com/logos/symbol/{parqet_sym}?format=png"
            ));
        }
        AssetClass::Commodity => {
            let etf = match slug.as_str() {
                "gold" => "GLD",
                "silver" => "SLV",
                _ => "GLD",
            };
            urls.push(format!(
                "https://assets.parqet.com/logos/symbol/{etf}?format=png"
            ));
        }
        AssetClass::Forex => {
            let parqet_sym = info
                .base_asset
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
                .to_ascii_uppercase();
            if !parqet_sym.is_empty() {
                urls.push(format!(
                    "https://assets.parqet.com/logos/symbol/{parqet_sym}?format=png"
                ));
            }
        }
        AssetClass::CryptoPerp
        | AssetClass::CryptoSpot
        | AssetClass::CardanoDex
        | AssetClass::OnChainDex => {
            // Verified official OKX high-res asset CDN (covers BTC, ADA, SOL, NIGHT, HYPE, ETH, XRP, SUI, DOGE, etc.)
            urls.push(format!(
                "https://static.okx.com/cdn/oksupport/asset/currency/icon/{slug}.png"
            ));
            // Official GitHub cryptocurrency-icons fallback
            urls.push(format!(
                "https://raw.githubusercontent.com/spothq/cryptocurrency-icons/master/128/color/{slug}.png"
            ));
        }
    }
    urls
}

async fn download_valid_image(client: &reqwest::Client, url: &str) -> Option<Vec<u8>> {
    let resp = client
        .get(url)
        .header("User-Agent", "OmaCharts/1.0")
        .timeout(std::time::Duration::from_secs(4))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?;
    if is_valid_raster_image(&bytes) {
        Some(bytes.to_vec())
    } else {
        None
    }
}

async fn lookup_coingecko_logo_url(client: &reqwest::Client, base_asset: &str) -> Option<String> {
    let q = urlencoding::encode(base_asset);
    let url = format!("https://api.coingecko.com/api/v3/search?query={q}");
    let resp = client
        .get(&url)
        .header("User-Agent", "OmaCharts/1.0")
        .timeout(std::time::Duration::from_secs(4))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let val: serde_json::Value = resp.json().await.ok()?;
    let coins = val.get("coins")?.as_array()?;
    let target = base_asset.trim().to_ascii_uppercase();
    for c in coins {
        let sym = c.get("symbol").and_then(|v| v.as_str()).unwrap_or("");
        if sym.eq_ignore_ascii_case(&target) {
            if let Some(img) = c
                .get("large")
                .or_else(|| c.get("thumb"))
                .and_then(|v| v.as_str())
                .filter(|u| u.starts_with("http"))
            {
                return Some(img.to_string());
            }
        }
    }
    None
}

/// Ensures the official brand logo for `info` is downloaded and cached on disk.
/// Returns the local cached image path (works offline once cached!).
pub async fn ensure_official_logo(
    client: &reqwest::Client,
    cache_dir: &Path,
    info: &MarketInfo,
) -> Option<PathBuf> {
    let slug = logo_slug(&info.base_asset);
    if let Some(existing) = cached_logo_path(cache_dir, &slug) {
        return Some(existing);
    }
    if is_negatively_cached(&slug) {
        return None;
    }
    let _ = std::fs::create_dir_all(cache_dir);
    let dest = cache_dir.join(format!("{slug}.png"));

    for url in candidate_logo_urls(info) {
        if let Some(bytes) = download_valid_image(client, &url).await {
            let tmp = cache_dir.join(format!(".{slug}.tmp"));
            if std::fs::write(&tmp, &bytes).is_ok() && std::fs::rename(&tmp, &dest).is_ok() {
                return Some(dest);
            }
        }
    }

    // CoinGecko official logo lookup fallback for long-tail crypto/Cardano tokens (SNEK, MIN, STRIKE, etc.)
    if matches!(
        info.asset_class,
        AssetClass::CryptoPerp
            | AssetClass::CryptoSpot
            | AssetClass::CardanoDex
            | AssetClass::OnChainDex
    ) {
        if let Some(cg_url) = lookup_coingecko_logo_url(client, &info.base_asset).await {
            if let Some(bytes) = download_valid_image(client, &cg_url).await {
                let tmp = cache_dir.join(format!(".{slug}.tmp"));
                if std::fs::write(&tmp, &bytes).is_ok() && std::fs::rename(&tmp, &dest).is_ok() {
                    return Some(dest);
                }
            }
        }
    }

    mark_negative(&slug);
    None
}
