use crate::types::{
    AssetClass, Candle, MarketInfo, ProviderId, badge_color_for_asset, f64_ord::TickSize,
    tick_size_to_decimals,
};
use serde_json::Value;

const COINBASE_BASE: &str = "https://api.exchange.coinbase.com";

fn cb_granularity(tf: &str) -> u32 {
    match tf {
        "1m" => 60,
        "3m" | "5m" => 300,
        "15m" | "30m" => 900,
        "1h" | "2h" | "4h" => 3600,
        "6h" | "8h" | "12h" => 21600,
        _ => 86400,
    }
}

pub async fn fetch_markets(client: &reqwest::Client) -> Result<Vec<MarketInfo>, String> {
    let raw: Value = client
        .get(format!("{COINBASE_BASE}/products"))
        .header("User-Agent", "OmaCharts/0.1")
        .send()
        .await
        .map_err(|e| format!("Coinbase products: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Coinbase products json: {e}"))?;

    let rows = raw
        .as_array()
        .ok_or_else(|| "Coinbase missing array".to_string())?;

    let mut out = Vec::new();
    for item in rows {
        let Some(id) = item.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        if item.get("quote_currency").and_then(|v| v.as_str()) != Some("USD") {
            continue;
        }
        if item.get("status").and_then(|v| v.as_str()) != Some("online") {
            continue;
        }
        let base = item
            .get("base_currency")
            .and_then(|v| v.as_str())
            .unwrap_or(id);
        let tick = item
            .get("quote_increment")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(0.01);
        out.push(MarketInfo {
            provider: ProviderId::Coinbase,
            symbol: id.to_string(),
            base_asset: base.to_string(),
            quote_asset: "USD".to_string(),
            display_name: format!("{base}/USD (Coinbase)"),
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
    product_id: &str,
    interval: &str,
    limit: usize,
    end_time_ms: Option<i64>,
) -> Result<Vec<Candle>, String> {
    let gran = cb_granularity(interval) as i64;
    let target = limit.clamp(16, 1500);
    let pages = target.div_ceil(300).min(5);
    let anchor_end_sec = end_time_ms
        .map(|ms| ms / 1000)
        .unwrap_or_else(|| chrono::Utc::now().timestamp());
    let span_sec = 300 * gran;
    let encoded_id = urlencoding::encode(product_id);

    let futs = (0..pages).map(|page| {
        let end_sec = anchor_end_sec - (page as i64) * span_sec;
        let start_sec = end_sec - span_sec;
        let url = format!(
            "{COINBASE_BASE}/products/{encoded_id}/candles?granularity={gran}&start={start_sec}&end={end_sec}"
        );
        async move {
            let resp = client
                .get(&url)
                .header("User-Agent", "OmaCharts/0.1")
                .send()
                .await
                .ok()?;
            let raw = resp.json::<Value>().await.ok()?;
            let rows = raw.as_array()?;
            let mut page_out = Vec::with_capacity(rows.len());
            for row in rows {
                let Some(arr) = row.as_array() else { continue };
                if arr.len() < 6 {
                    continue;
                }
                // Coinbase format: [time, low, high, open, close, volume]
                let time = arr[0].as_i64().unwrap_or(0);
                let low = arr[1].as_f64().unwrap_or(0.0);
                let high = arr[2].as_f64().unwrap_or(0.0);
                let open = arr[3].as_f64().unwrap_or(0.0);
                let close = arr[4].as_f64().unwrap_or(0.0);
                let vol = arr[5].as_f64().unwrap_or(0.0);
                if time <= 0 || open <= 0.0 {
                    continue;
                }
                page_out.push(Candle {
                    time,
                    open,
                    high,
                    low,
                    close,
                    volume: vol,
                    quote_volume: vol * close,
                    taker_buy_volume: if close >= open { vol } else { 0.0 },
                    trades: 0,
                    global_volume: Some(vol),
                });
            }
            Some(page_out)
        }
    });

    let mut out = Vec::with_capacity(target);
    for page_bars in futures_util::future::join_all(futs).await.into_iter().flatten() {
        out.extend(page_bars);
    }
    out.sort_by_key(|c| c.time);
    out.dedup_by_key(|c| c.time);
    Ok(out)
}
