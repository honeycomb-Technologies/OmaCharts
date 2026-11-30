use crate::types::{
    AssetClass, Candle, MarketInfo, ProviderId, badge_color_for_asset, f64_ord::TickSize,
    parse_timeframe_seconds,
};
use serde_json::Value;

const HL_INFO: &str = "https://api.hyperliquid.xyz/info";

fn val_f64(v: &Value) -> f64 {
    v.as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .or_else(|| v.as_f64())
        .unwrap_or(0.0)
}

pub async fn fetch_markets(client: &reqwest::Client) -> Result<Vec<MarketInfo>, String> {
    let raw: Value = client
        .post(HL_INFO)
        .json(&serde_json::json!({"type": "meta"}))
        .send()
        .await
        .map_err(|e| format!("Hyperliquid meta: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Hyperliquid meta json: {e}"))?;

    let universe = raw
        .get("universe")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Hyperliquid missing universe".to_string())?;

    let mut out = Vec::with_capacity(universe.len());
    for item in universe {
        let Some(name) = item.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let sz_dec = item.get("szDecimals").and_then(|v| v.as_u64()).unwrap_or(2);
        let price_dec = (6u64.saturating_sub(sz_dec)).clamp(1, 6) as u8;
        let tick = 10f64.powi(-(price_dec as i32));
        out.push(MarketInfo {
            provider: ProviderId::Hyperliquid,
            symbol: name.to_string(),
            base_asset: name.to_string(),
            quote_asset: "USD".to_string(),
            display_name: format!("{name} Perp (Hyperliquid)"),
            asset_class: AssetClass::CryptoPerp,
            tick_size: TickSize(tick),
            price_decimals: price_dec,
            okx_volume_symbol: None,
            badge_color: badge_color_for_asset(name),
        });
    }
    Ok(out)
}

pub async fn fetch_candles(
    client: &reqwest::Client,
    coin: &str,
    interval: &str,
    limit: usize,
    end_time_ms: Option<i64>,
) -> Result<Vec<Candle>, String> {
    let step_sec = parse_timeframe_seconds(interval).unwrap_or(900);
    let end_ms = end_time_ms.unwrap_or_else(|| chrono::Utc::now().timestamp_millis());
    let start_ms = end_ms - (limit.min(5000) as i64) * step_sec * 1000;

    let raw: Value = client
        .post(HL_INFO)
        .json(&serde_json::json!({
            "type": "candleSnapshot",
            "req": {
                "coin": coin,
                "interval": interval,
                "startTime": start_ms,
                "endTime": end_ms
            }
        }))
        .send()
        .await
        .map_err(|e| format!("Hyperliquid candles: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Hyperliquid candles json: {e}"))?;

    let rows = raw
        .as_array()
        .ok_or_else(|| "Hyperliquid candles invalid response".to_string())?;
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let t_ms = r.get("t").and_then(|v| v.as_i64()).unwrap_or(0);
        let open = val_f64(&r["o"]);
        let high = val_f64(&r["h"]);
        let low = val_f64(&r["l"]);
        let close = val_f64(&r["c"]);
        let vol = val_f64(&r["v"]);
        if t_ms <= 0 || open <= 0.0 || close <= 0.0 {
            continue;
        }
        out.push(Candle {
            time: t_ms / 1000,
            open,
            high,
            low,
            close,
            volume: vol,
            quote_volume: vol * close,
            taker_buy_volume: if close >= open { vol } else { 0.0 },
            trades: r.get("n").and_then(|v| v.as_u64()).unwrap_or(0),
            global_volume: Some(vol),
        });
    }
    out.sort_by_key(|c| c.time);
    out.dedup_by_key(|c| c.time);
    Ok(out)
}
