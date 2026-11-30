use crate::types::{
    AssetClass, Candle, MarketInfo, ProviderId, badge_color_for_asset, f64_ord::TickSize,
    tick_size_to_decimals,
};
use serde_json::Value;

const DYDX_BASE: &str = "https://indexer.dydx.trade/v4";

fn dydx_resolution(tf: &str) -> &'static str {
    match tf {
        "1m" => "1MIN",
        "3m" | "5m" => "5MINS",
        "15m" => "15MINS",
        "30m" => "30MINS",
        "1h" | "2h" => "1HOUR",
        "4h" | "6h" | "8h" | "12h" => "4HOURS",
        _ => "1DAY",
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
        .get(format!("{DYDX_BASE}/perpetualMarkets"))
        .send()
        .await
        .map_err(|e| format!("dYdX markets: {e}"))?
        .json()
        .await
        .map_err(|e| format!("dYdX markets json: {e}"))?;

    let markets = raw
        .get("markets")
        .and_then(|v| v.as_object())
        .ok_or_else(|| "dYdX missing markets".to_string())?;

    let mut out = Vec::new();
    for (ticker, val) in markets {
        if val.get("status").and_then(|v| v.as_str()) != Some("ACTIVE") {
            continue;
        }
        let base = ticker.split('-').next().unwrap_or(ticker);
        let tick = val_f64(&val["tickSize"]).max(1e-6);
        out.push(MarketInfo {
            provider: ProviderId::Dydx,
            symbol: ticker.clone(),
            base_asset: base.to_string(),
            quote_asset: "USD".to_string(),
            display_name: format!("{base} Perp (dYdX v4)"),
            asset_class: AssetClass::CryptoPerp,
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
    ticker: &str,
    interval: &str,
    limit: usize,
    end_time_ms: Option<i64>,
) -> Result<Vec<Candle>, String> {
    let res = dydx_resolution(interval);
    let mut url = format!(
        "{DYDX_BASE}/candles/perpetualMarkets/{}?resolution={res}&limit={}",
        urlencoding::encode(ticker),
        limit.min(1000)
    );
    if let Some(et_ms) = end_time_ms
        && let Some(dt) = chrono::DateTime::from_timestamp_millis(et_ms)
    {
        url.push_str(&format!("&toISO={}", urlencoding::encode(&dt.to_rfc3339())));
    }
    let raw: Value = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("dYdX candles: {e}"))?
        .json()
        .await
        .map_err(|e| format!("dYdX candles json: {e}"))?;

    let rows = raw
        .get("candles")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "dYdX missing candles".to_string())?;

    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let time = r
            .get("startedAt")
            .and_then(|v| v.as_str())
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.timestamp())
            .unwrap_or(0);
        let open = val_f64(&r["open"]);
        let high = val_f64(&r["high"]);
        let low = val_f64(&r["low"]);
        let close = val_f64(&r["close"]);
        let vol = val_f64(&r["baseTokenVolume"]);
        let qvol = val_f64(&r["usdVolume"]);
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
            trades: r.get("trades").and_then(|v| v.as_u64()).unwrap_or(0),
            global_volume: Some(vol),
        });
    }
    out.sort_by_key(|c| c.time);
    out.dedup_by_key(|c| c.time);
    Ok(out)
}
