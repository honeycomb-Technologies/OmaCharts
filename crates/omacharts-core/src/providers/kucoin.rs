use crate::types::{
    AssetClass, Candle, MarketInfo, ProviderId, badge_color_for_asset, f64_ord::TickSize,
    tick_size_to_decimals,
};
use serde_json::Value;

const KUCOIN_BASE: &str = "https://api.kucoin.com/api/v1";

fn kucoin_type(tf: &str) -> &'static str {
    match tf {
        "1m" => "1min",
        "3m" => "3min",
        "5m" => "5min",
        "15m" => "15min",
        "30m" => "30min",
        "1h" => "1hour",
        "2h" => "2hour",
        "4h" => "4hour",
        "6h" => "6hour",
        "8h" => "8hour",
        "12h" => "12hour",
        "1d" | "3d" => "1day",
        "1w" => "1week",
        "1M" => "1month",
        _ => "15min",
    }
}

fn val_f64(v: &Value) -> f64 {
    v.as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .or_else(|| v.as_f64())
        .unwrap_or(0.0)
}

pub async fn fetch_markets(client: &reqwest::Client) -> Result<Vec<MarketInfo>, String> {
    let raw: Value = client
        .get(format!("{KUCOIN_BASE}/symbols"))
        .send()
        .await
        .map_err(|e| format!("KuCoin symbols: {e}"))?
        .json()
        .await
        .map_err(|e| format!("KuCoin symbols json: {e}"))?;

    let rows = raw
        .get("data")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "KuCoin missing data".to_string())?;

    let mut out = Vec::new();
    for item in rows {
        if item.get("quoteCurrency").and_then(|v| v.as_str()) != Some("USDT") {
            continue;
        }
        if item.get("enableTrading").and_then(|v| v.as_bool()) != Some(true) {
            continue;
        }
        let Some(sym) = item.get("symbol").and_then(|v| v.as_str()) else {
            continue;
        };
        let base = item
            .get("baseCurrency")
            .and_then(|v| v.as_str())
            .unwrap_or(sym);
        let tick = val_f64(&item["priceIncrement"]).max(1e-6);
        out.push(MarketInfo {
            provider: ProviderId::Kucoin,
            symbol: sym.to_string(),
            base_asset: base.to_string(),
            quote_asset: "USDT".to_string(),
            display_name: format!("{base}/USDT (KuCoin)"),
            asset_class: AssetClass::CryptoSpot,
            tick_size: TickSize(tick),
            price_decimals: tick_size_to_decimals(tick),
            okx_volume_symbol: None,
            badge_color: badge_color_for_asset(base),
        });
    }
    Ok(out)
}

pub async fn fetch_candles(
    client: &reqwest::Client,
    symbol: &str,
    interval: &str,
    limit: usize,
    end_time_ms: Option<i64>,
) -> Result<Vec<Candle>, String> {
    let ktype = kucoin_type(interval);
    let step_sec = crate::types::parse_timeframe_seconds(interval).unwrap_or(900);
    let end_sec = end_time_ms
        .map(|ms| ms / 1000)
        .unwrap_or_else(|| chrono::Utc::now().timestamp());
    let start_sec = end_sec - (limit.clamp(200, 1500) as i64) * step_sec;
    let url = format!(
        "{KUCOIN_BASE}/market/candles?symbol={}&type={ktype}&startAt={start_sec}&endAt={end_sec}",
        urlencoding::encode(symbol)
    );
    let raw: Value = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("KuCoin candles: {e}"))?
        .json()
        .await
        .map_err(|e| format!("KuCoin candles json: {e}"))?;

    let rows = raw
        .get("data")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "KuCoin candles missing data".to_string())?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(arr) = row.as_array() else { continue };
        if arr.len() < 7 {
            continue;
        }
        // KuCoin format: [time, open, close, high, low, volume, turnover]
        let time = arr[0]
            .as_str()
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);
        let open = val_f64(&arr[1]);
        let close = val_f64(&arr[2]);
        let high = val_f64(&arr[3]);
        let low = val_f64(&arr[4]);
        let vol = val_f64(&arr[5]);
        let qvol = val_f64(&arr[6]);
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
            quote_volume: qvol,
            taker_buy_volume: if close >= open { vol } else { 0.0 },
            trades: 0,
            global_volume: Some(vol),
        });
    }
    out.sort_by_key(|c| c.time);
    out.dedup_by_key(|c| c.time);
    Ok(out)
}
