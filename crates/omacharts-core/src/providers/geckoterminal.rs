use crate::types::{
    AssetClass, Candle, MarketInfo, ProviderId, badge_color_for_asset, f64_ord::TickSize,
};
use serde_json::Value;

const GT_BASE: &str = "https://api.geckoterminal.com/api/v2";

fn gt_timeframe(tf: &str) -> (&'static str, u32) {
    match tf {
        "1m" => ("minute", 1),
        "3m" | "5m" => ("minute", 5),
        "15m" | "30m" => ("minute", 15),
        "1h" | "2h" => ("hour", 1),
        "4h" | "6h" | "8h" => ("hour", 4),
        "12h" => ("hour", 12),
        _ => ("day", 1),
    }
}

/// Fetches top on-chain pools for a given chain (e.g. `"cardano"`, `"solana"`, `"base"`, `"eth"`).
/// Symbol format is `{network}:{pool_address}` so any DEX pair across 150+ chains can be charted.
pub async fn fetch_top_pools(
    client: &reqwest::Client,
    network: &str,
) -> Result<Vec<MarketInfo>, String> {
    let url = format!("{GT_BASE}/networks/{network}/pools?include=base_token&page=1");
    let raw: Value = client
        .get(&url)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| format!("GeckoTerminal {network}: {e}"))?
        .json()
        .await
        .map_err(|e| format!("GeckoTerminal json: {e}"))?;

    parse_pools(&raw, network)
}

pub async fn search_pools(
    client: &reqwest::Client,
    query: &str,
    network: Option<&str>,
) -> Result<Vec<MarketInfo>, String> {
    let mut url = format!(
        "{GT_BASE}/search/pools?query={}&include=base_token&page=1",
        urlencoding::encode(query)
    );
    if let Some(net) = network {
        url.push_str(&format!("&network={net}"));
    }
    let raw: Value = client
        .get(&url)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| format!("GeckoTerminal search: {e}"))?
        .json()
        .await
        .map_err(|e| format!("GeckoTerminal search json: {e}"))?;

    parse_pools(&raw, network.unwrap_or("cardano"))
}

fn parse_pools(raw: &Value, default_network: &str) -> Result<Vec<MarketInfo>, String> {
    // Register official token image_urls returned directly in GeckoTerminal's `included` array
    if let Some(included) = raw.get("included").and_then(|v| v.as_array()) {
        for tok in included {
            if let Some(attrs) = tok.get("attributes") {
                let sym = attrs.get("symbol").and_then(|v| v.as_str()).unwrap_or("");
                let img = attrs.get("image_url").and_then(|v| v.as_str()).unwrap_or("");
                if !sym.is_empty() && img.starts_with("http") && !img.contains("missing.png") {
                    crate::logos::register_stream_icon_url(sym, img.to_string());
                }
            }
        }
    }

    let Some(data) = raw.get("data").and_then(|v| v.as_array()) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for item in data.iter().take(25) {
        let Some(attrs) = item.get("attributes") else {
            continue;
        };
        let Some(addr) = attrs.get("address").and_then(|v| v.as_str()) else {
            continue;
        };
        let name = attrs
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("DEX Pool");
        let net = item
            .get("relationships")
            .and_then(|r| r.get("network"))
            .and_then(|n| n.get("data"))
            .and_then(|d| d.get("id"))
            .and_then(|id| id.as_str())
            .unwrap_or(default_network);
        let base = name.split('/').next().unwrap_or(name).trim();
        let price = attrs
            .get("base_token_price_usd")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(0.01);
        let dec: u8 = if price >= 100.0 {
            2
        } else if price >= 1.0 {
            4
        } else if price >= 0.01 {
            6
        } else {
            8
        };
        let tick = 10f64.powi(-(dec as i32));
        out.push(MarketInfo {
            provider: ProviderId::GeckoTerminal,
            symbol: format!("{net}:{addr}"),
            base_asset: base.to_string(),
            quote_asset: "USD".to_string(),
            display_name: format!("{name} ({net} DEX)"),
            asset_class: if net == "cardano" {
                AssetClass::CardanoDex
            } else {
                AssetClass::OnChainDex
            },
            tick_size: TickSize(tick),
            price_decimals: dec,
            okx_volume_symbol: None,
            badge_color: badge_color_for_asset(base),
        });
    }
    Ok(out)
}

pub async fn fetch_candles(
    client: &reqwest::Client,
    network_and_pool: &str,
    interval: &str,
    limit: usize,
    end_time_ms: Option<i64>,
) -> Result<Vec<Candle>, String> {
    let Some((network, pool_addr)) = network_and_pool.split_once(':') else {
        return Err(format!(
            "Invalid GeckoTerminal symbol '{network_and_pool}' (expected network:pool_address)"
        ));
    };
    let (tf_path, agg) = gt_timeframe(interval);
    let mut url = format!(
        "{GT_BASE}/networks/{network}/pools/{pool_addr}/ohlcv/{tf_path}?aggregate={agg}&limit={}&currency=usd",
        limit.min(1000)
    );
    if let Some(et_ms) = end_time_ms {
        url.push_str(&format!("&before_timestamp={}", et_ms / 1000));
    }
    let raw: Value = client
        .get(&url)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| format!("GeckoTerminal ohlcv: {e}"))?
        .json()
        .await
        .map_err(|e| format!("GeckoTerminal ohlcv json: {e}"))?;

    let rows = raw
        .get("data")
        .and_then(|d| d.get("attributes"))
        .and_then(|a| a.get("ohlcv_list"))
        .and_then(|v| v.as_array())
        .ok_or_else(|| "GeckoTerminal missing ohlcv_list".to_string())?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(arr) = row.as_array() else { continue };
        if arr.len() < 6 {
            continue;
        }
        let time = arr[0].as_i64().unwrap_or(0);
        let open = arr[1].as_f64().unwrap_or(0.0);
        let high = arr[2].as_f64().unwrap_or(0.0);
        let low = arr[3].as_f64().unwrap_or(0.0);
        let close = arr[4].as_f64().unwrap_or(0.0);
        let vol = arr[5].as_f64().unwrap_or(0.0);
        if time <= 0 || open <= 0.0 {
            continue;
        }
        out.push(Candle {
            time,
            open,
            high,
            low,
            close,
            volume: vol,
            quote_volume: vol,
            taker_buy_volume: if close >= open { vol } else { 0.0 },
            trades: 0,
            global_volume: Some(vol),
        });
    }
    out.sort_by_key(|c| c.time);
    out.dedup_by_key(|c| c.time);
    Ok(out)
}
