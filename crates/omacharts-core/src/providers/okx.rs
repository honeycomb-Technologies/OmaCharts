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

async fn fetch_okx_page(
    client: &reqwest::Client,
    inst_id: &str,
    bar: &str,
    ep: &str,
    page_lim: usize,
    cursor: Option<i64>,
) -> Option<(Vec<Candle>, i64, usize)> {
    let mut url = format!(
        "{OKX_BASE}/market/{ep}?instId={}&bar={bar}&limit={page_lim}",
        urlencoding::encode(inst_id)
    );
    if let Some(a) = cursor {
        url.push_str(&format!("&after={a}"));
    }
    let resp = client.get(&url).send().await.ok()?;
    let raw = resp.json::<Value>().await.ok()?;
    if raw.get("code").and_then(|v| v.as_str()) != Some("0") {
        return None;
    }
    let rows = raw.get("data").and_then(|v| v.as_array())?;
    let row_count = rows.len();
    if row_count == 0 {
        return Some((Vec::new(), i64::MAX, 0));
    }
    let mut page_out = Vec::with_capacity(row_count);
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
        page_out.push(Candle {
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
    Some((page_out, oldest, row_count))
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

    // Fixed-duration intervals can be paginated in bounded parallel waves (~5x faster than sequential).
    let step_ms = if eff_interval != "1M" {
        crate::types::parse_timeframe_seconds(eff_interval).map(|s| s * 1000)
    } else {
        None
    };

    if pages > 1
        && let Some(step) = step_ms
    {
        let anchor_ms = after_ms.unwrap_or_else(|| chrono::Utc::now().timestamp_millis());
        let stride_ms = step.saturating_mul(298);
        const WAVE_SIZE: usize = 5;
        let mut page_idx = 0usize;
        while page_idx < pages && all.len() < target {
            let wave_end = (page_idx + WAVE_SIZE).min(pages);
            let mut futs = Vec::with_capacity(wave_end - page_idx);
            for p in page_idx..wave_end {
                let page_lim = if p + 1 == pages {
                    (target.saturating_sub(p * 298)).clamp(30, 300)
                } else {
                    300
                };
                let (ep, cursor) = if p == 0 && after_ms.is_none() {
                    ("candles", None)
                } else {
                    let c = anchor_ms.saturating_sub(stride_ms.saturating_mul(p as i64));
                    ("history-candles", Some(c))
                };
                futs.push(fetch_okx_page(client, inst_id, bar, ep, page_lim, cursor));
            }
            let wave_results = futures_util::future::join_all(futs).await;
            let mut hit_inception = false;
            for res in wave_results {
                match res {
                    Some((bars, _, count)) => {
                        if count < 20 {
                            hit_inception = true;
                        }
                        all.extend(bars);
                    }
                    None => {
                        hit_inception = true;
                    }
                }
            }
            if hit_inception {
                break;
            }
            page_idx = wave_end;
        }
    } else {
        let mut cursor = after_ms;
        for page in 0..pages {
            let ep = if page == 0 && cursor.is_none() {
                "candles"
            } else {
                "history-candles"
            };
            let page_lim = (target - all.len()).min(300);
            let Some((bars, oldest, row_count)) =
                fetch_okx_page(client, inst_id, bar, ep, page_lim, cursor).await
            else {
                break;
            };
            if row_count == 0 {
                break;
            }
            all.extend(bars);
            if row_count < 20 || oldest == i64::MAX || Some(oldest) == cursor || all.len() >= target {
                break;
            }
            cursor = Some(oldest);
        }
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
