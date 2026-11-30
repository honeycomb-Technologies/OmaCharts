use crate::types::{
    AssetClass, Candle, MarketInfo, ProviderId, badge_color_for_asset, f64_ord::TickSize,
    tick_size_to_decimals,
};
use serde_json::Value;
use std::collections::HashMap;

const OKX_BASE: &str = "https://www.okx.com/api/v5";

fn okx_bar(tf: &str) -> Option<&'static str> {
    Some(match tf {
        "1m" => "1m",
        "3m" => "3m",
        "5m" => "5m",
        "15m" => "15m",
        "30m" => "30m",
        "1h" => "1H",
        "2h" => "2H",
        "4h" => "4H",
        "6h" => "6Hutc",
        "12h" => "12Hutc",
        "1d" => "1Dutc",
        "3d" => "3Dutc",
        "1w" => "1Wutc",
        "1M" => "1Mutc",
        _ => return None,
    })
}

fn val_f64(v: &Value) -> f64 {
    v.as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .or_else(|| v.as_f64())
        .unwrap_or(0.0)
}

pub async fn fetch_markets(client: &reqwest::Client) -> Result<Vec<MarketInfo>, String> {
    let raw: Value = client
        .get(format!("{OKX_BASE}/public/instruments?instType=SWAP"))
        .send()
        .await
        .map_err(|e| format!("OKX instruments: {e}"))?
        .json()
        .await
        .map_err(|e| format!("OKX instruments json: {e}"))?;

    let rows = raw
        .get("data")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "OKX missing data".to_string())?;

    let mut out = Vec::new();
    for item in rows {
        let Some(inst) = item.get("instId").and_then(|v| v.as_str()) else {
            continue;
        };
        if !inst.ends_with("-USDT-SWAP") {
            continue;
        }
        let base = inst.split('-').next().unwrap_or(inst);
        let tick = val_f64(&item["tickSz"]).max(1e-6);
        out.push(MarketInfo {
            provider: ProviderId::Okx,
            symbol: inst.to_string(),
            base_asset: base.to_string(),
            quote_asset: "USDT".to_string(),
            display_name: format!("{base} Perp (OKX)"),
            asset_class: AssetClass::CryptoPerp,
            tick_size: TickSize(tick),
            price_decimals: tick_size_to_decimals(tick),
            okx_volume_symbol: Some(inst.to_string()),
            badge_color: badge_color_for_asset(base),
        });
    }
    Ok(out)
}

pub async fn fetch_candles(
    client: &reqwest::Client,
    inst_id: &str,
    interval: &str,
    limit: usize,
    after_ms: Option<i64>,
) -> Result<Vec<Candle>, String> {
    let resample_8h = interval == "8h";
    let eff_interval = if resample_8h { "4h" } else { interval };
    let Some(bar) = okx_bar(eff_interval) else {
        return Ok(Vec::new());
    };
    let eff_limit = if resample_8h { limit.saturating_mul(2) } else { limit };
    let target = eff_limit.clamp(16, 4500);
    let pages = target.div_ceil(300).min(15);
    let mut all = Vec::with_capacity(target);
    let mut cursor = after_ms;

    for page in 0..pages {
        let ep = if page == 0 && cursor.is_none() {
            "candles"
        } else {
            "history-candles"
        };
        let page_lim = (target - all.len()).min(300);
        let mut url = format!(
            "{OKX_BASE}/market/{ep}?instId={}&bar={bar}&limit={page_lim}",
            urlencoding::encode(inst_id)
        );
        if let Some(a) = cursor {
            url.push_str(&format!("&after={a}"));
        }
        let Ok(resp) = client.get(&url).send().await else {
            break;
        };
        let Ok(raw) = resp.json::<Value>().await else {
            break;
        };
        if raw.get("code").and_then(|v| v.as_str()) != Some("0") {
            break;
        }
        let Some(rows) = raw.get("data").and_then(|v| v.as_array()) else {
            break;
        };
        if rows.is_empty() {
            break;
        }
        let mut oldest = i64::MAX;
        for row in rows {
            let Some(arr) = row.as_array() else { continue };
            if arr.len() < 8 {
                continue;
            }
            let ts_ms = arr[0]
                .as_str()
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0);
            if ts_ms <= 0 {
                continue;
            }
            oldest = oldest.min(ts_ms);
            let open = val_f64(&arr[1]);
            let high = val_f64(&arr[2]);
            let low = val_f64(&arr[3]);
            let close = val_f64(&arr[4]);
            let vol = val_f64(&arr[6]);
            let qvol = val_f64(&arr[7]);
            all.push(Candle {
                time: ts_ms / 1000,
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
        if rows.len() < 20 || oldest == i64::MAX || Some(oldest) == cursor || all.len() >= target {
            break;
        }
        cursor = Some(oldest);
    }

    all.sort_by_key(|c| c.time);
    all.dedup_by_key(|c| c.time);
    if resample_8h {
        all = crate::types::resample_candles(&all, "8h");
    }
    Ok(all)
}

pub fn merge_global_volume(primary: &mut [Candle], okx: &[Candle]) {
    if okx.is_empty() {
        return;
    }
    let map: HashMap<i64, f64> = okx.iter().map(|c| (c.time, c.volume)).collect();
    for c in primary.iter_mut() {
        if let Some(&gv) = map.get(&c.time) {
            c.global_volume = Some(gv);
        }
    }
}
