use crate::types::{
    AssetClass, Candle, MarketInfo, ProviderId, badge_color_for_asset, f64_ord::TickSize,
};
use serde_json::Value;

const KRAKEN_BASE: &str = "https://api.kraken.com/0/public";

fn kraken_interval_min(tf: &str) -> u32 {
    match tf {
        "1m" => 1,
        "3m" | "5m" => 5,
        "15m" => 15,
        "30m" => 30,
        "1h" | "2h" => 60,
        "4h" | "6h" | "8h" | "12h" => 240,
        "1d" | "3d" => 1440,
        "1w" => 10080,
        "1M" => 21600,
        _ => 15,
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
        .get(format!("{KRAKEN_BASE}/AssetPairs"))
        .send()
        .await
        .map_err(|e| format!("Kraken AssetPairs: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Kraken AssetPairs json: {e}"))?;

    let result = raw
        .get("result")
        .and_then(|v| v.as_object())
        .ok_or_else(|| "Kraken missing result".to_string())?;

    let mut out = Vec::new();
    for (pair_key, val) in result {
        let Some(wsname) = val.get("wsname").and_then(|v| v.as_str()) else {
            continue;
        };
        if !wsname.ends_with("/USD") {
            continue;
        }
        let base_raw = wsname.split('/').next().unwrap_or(pair_key);
        let base = if base_raw == "XBT" { "BTC" } else { base_raw };
        let dec = val.get("pair_decimals").and_then(|v| v.as_u64()).unwrap_or(4).min(8) as u8;
        let tick = 10f64.powi(-(dec as i32));
        out.push(MarketInfo {
            provider: ProviderId::Kraken,
            symbol: pair_key.clone(),
            base_asset: base.to_string(),
            quote_asset: "USD".to_string(),
            display_name: format!("{base}/USD (Kraken)"),
            asset_class: AssetClass::CryptoSpot,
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
    pair: &str,
    interval: &str,
) -> Result<Vec<Candle>, String> {
    let min = kraken_interval_min(interval);
    let url = format!(
        "{KRAKEN_BASE}/OHLC?pair={}&interval={min}",
        urlencoding::encode(pair)
    );
    let raw: Value = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Kraken OHLC: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Kraken OHLC json: {e}"))?;

    let result = raw
        .get("result")
        .and_then(|v| v.as_object())
        .ok_or_else(|| "Kraken OHLC missing result".to_string())?;

    let rows = result
        .iter()
        .find(|(k, _)| k.as_str() != "last")
        .and_then(|(_, v)| v.as_array())
        .ok_or_else(|| "Kraken OHLC missing rows".to_string())?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(arr) = row.as_array() else { continue };
        if arr.len() < 8 {
            continue;
        }
        let time = arr[0].as_i64().unwrap_or(0);
        let open = val_f64(&arr[1]);
        let high = val_f64(&arr[2]);
        let low = val_f64(&arr[3]);
        let close = val_f64(&arr[4]);
        let vol = val_f64(&arr[6]);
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
            quote_volume: vol * close,
            taker_buy_volume: if close >= open { vol } else { 0.0 },
            trades: arr[7].as_u64().unwrap_or(0),
            global_volume: Some(vol),
        });
    }
    out.sort_by_key(|c| c.time);
    out.dedup_by_key(|c| c.time);
    Ok(out)
}
