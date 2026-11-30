use crate::types::{
    AssetClass, Candle, MarketInfo, ProviderId, StrikePriceType, TickerSnapshot,
    badge_color_for_asset, f64_ord::TickSize, tick_size_to_decimals,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use std::collections::HashMap;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

const STRIKE_REST: &str = "https://api.strikefinance.org/price/v2";
const STRIKE_WS: &str = "wss://api.strikefinance.org/ws/price";

const OKX_SWAP_BASES: &[&str] = &[
    "ADA", "BTC", "NIGHT", "SOL", "ETH", "XRP", "SUI", "DOGE", "HYPE", "ENA", "NEAR", "UNI",
    "AAVE", "BNB", "ZEC", "PUMP", "LINK", "AVAX", "LTC", "BCH", "DOT", "ATOM", "ARB", "OP",
    "APT", "TIA", "INJ", "WIF", "PEPE", "BONK", "SHIB", "ONDO", "TRX", "TON", "TAO", "RENDER",
    "FET", "BERA", "TRUMP", "IP", "FARTCOIN",
];

fn val_f64(v: &Value) -> f64 {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
        .unwrap_or(0.0)
}

fn friendly_name(base: &str) -> String {
    match base {
        "ADA" => "Cardano",
        "BTC" => "Bitcoin",
        "NIGHT" => "Midnight",
        "SOL" => "Solana",
        "ETH" => "Ethereum",
        "XRP" => "Ripple",
        "SUI" => "Sui",
        "DOGE" => "Dogecoin",
        "HYPE" => "Hyperliquid",
        "XAU" => "Gold",
        "XAG" => "Silver",
        "WTI" => "Crude Oil",
        "NAS100" => "Nasdaq 100",
        "SP500" => "S&P 500",
        "NVDA" => "NVIDIA",
        "TSLA" => "Tesla",
        "GOOGL" => "Alphabet",
        "COIN" => "Coinbase",
        "MSTR" => "MicroStrategy",
        other => other,
    }
    .to_string()
}

pub async fn fetch_markets(client: &reqwest::Client) -> Result<Vec<MarketInfo>, String> {
    let raw: Value = client
        .get(format!("{STRIKE_REST}/exchangeInfo"))
        .send()
        .await
        .map_err(|e| format!("Strike exchangeInfo: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Strike exchangeInfo json: {e}"))?;

    let symbols = raw
        .get("symbols")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Strike exchangeInfo missing symbols".to_string())?;

    let mut out = Vec::with_capacity(symbols.len());
    for item in symbols {
        let Some(sym) = item.get("symbol").and_then(|v| v.as_str()) else {
            continue;
        };
        if item.get("status").and_then(|v| v.as_str()) == Some("halted") {
            continue;
        }
        let base = item
            .get("baseAsset")
            .and_then(|v| v.as_str())
            .unwrap_or_else(|| sym.split('-').next().unwrap_or(sym));
        let quote = item
            .get("quoteAsset")
            .and_then(|v| v.as_str())
            .unwrap_or("USD");

        let mut tick = 0.0001;
        if let Some(filters) = item.get("filters").and_then(|v| v.as_array()) {
            for f in filters {
                if f.get("filterType").and_then(|v| v.as_str()) == Some("PRICE_FILTER") {
                    let t = val_f64(&f["tickSize"]);
                    if t > 0.0 {
                        tick = t;
                    }
                }
            }
        }

        let decimals = tick_size_to_decimals(tick).max(if base == "NIGHT" { 6 } else { 0 });
        let okx_vol = if OKX_SWAP_BASES.contains(&base) {
            Some(format!("{base}-USDT-SWAP"))
        } else {
            None
        };

        let asset_class = match base {
            "XAU" | "XAG" | "WTI" => AssetClass::Commodity,
            "NAS100" | "SP500" => AssetClass::Index,
            "NVDA" | "TSLA" | "GOOGL" | "COIN" | "MSTR" | "AMD" | "INTC" | "MU" | "SNDK"
            | "AAOI" | "CRCL" => AssetClass::Equity,
            _ => AssetClass::CryptoPerp,
        };

        out.push(MarketInfo {
            provider: ProviderId::Strike,
            symbol: sym.to_string(),
            base_asset: base.to_string(),
            quote_asset: quote.to_string(),
            display_name: friendly_name(base),
            asset_class,
            tick_size: TickSize(tick),
            price_decimals: decimals,
            okx_volume_symbol: okx_vol,
            badge_color: badge_color_for_asset(base),
        });
    }

    let pinned = ["ADA-USD", "BTC-USD", "NIGHT-USD", "SOL-USD"];
    out.sort_by(|a, b| {
        let pa = pinned.iter().position(|p| *p == a.symbol);
        let pb = pinned.iter().position(|p| *p == b.symbol);
        match (pa, pb) {
            (Some(ia), Some(ib)) => ia.cmp(&ib),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.symbol.cmp(&b.symbol),
        }
    });
    Ok(out)
}

/// Maps Strike Finance TradFi/commodity perp base assets to Yahoo Finance symbols for
/// pre-launch historical stitching when scrolling earlier than Strike's inception date.
pub fn yahoo_backfill_symbol(base: &str) -> Option<&'static str> {
    Some(match base {
        "XAU" => "GC=F",
        "XAG" => "SI=F",
        "WTI" => "CL=F",
        "NAS100" => "^IXIC",
        "SP500" => "^GSPC",
        "NVDA" => "NVDA",
        "TSLA" => "TSLA",
        "GOOGL" => "GOOGL",
        "COIN" => "COIN",
        "MSTR" => "MSTR",
        "AMD" => "AMD",
        "INTC" => "INTC",
        "MU" => "MU",
        _ => return None,
    })
}

/// Fetches up to `limit` Strike Finance klines (paginating backwards via `endTime` in 1,500-bar pages).
pub async fn fetch_klines_paginated(
    client: &reqwest::Client,
    symbol: &str,
    interval: &str,
    price_type: StrikePriceType,
    limit: usize,
    end_time_ms: Option<i64>,
) -> Result<Vec<Candle>, String> {
    let target = limit.clamp(16, 6000);
    let pages = target.div_ceil(1500).min(4);
    let mut all = Vec::with_capacity(target);
    let mut cursor = end_time_ms;
    let mut prev_oldest_ms = i64::MAX;

    for _ in 0..pages {
        let page_lim = (target - all.len()).min(1500);
        let chunk = fetch_klines(client, symbol, interval, price_type, page_lim, cursor).await?;
        if chunk.is_empty() {
            break;
        }
        let oldest_ms = chunk.first().map(|c| c.time * 1000).unwrap_or(0);
        let got = chunk.len();
        all.extend(chunk);
        if oldest_ms <= 0
            || oldest_ms >= prev_oldest_ms
            || all.len() >= target
            || got < page_lim.saturating_sub(100).max(50)
        {
            break;
        }
        prev_oldest_ms = oldest_ms;
        cursor = Some(oldest_ms - 1);
    }
    all.sort_by_key(|c| c.time);
    all.dedup_by_key(|c| c.time);
    Ok(all)
}

pub async fn fetch_klines(
    client: &reqwest::Client,
    symbol: &str,
    interval: &str,
    price_type: StrikePriceType,
    limit: usize,
    end_time_ms: Option<i64>,
) -> Result<Vec<Candle>, String> {
    let mut url = format!(
        "{STRIKE_REST}/klines?symbol={}&interval={}&priceType={}&limit={}",
        urlencoding::encode(symbol),
        urlencoding::encode(interval),
        price_type.as_param(),
        limit.min(1500)
    );
    if let Some(et) = end_time_ms {
        url.push_str(&format!("&endTime={et}"));
    }

    let raw: Value = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Strike klines: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Strike klines json: {e}"))?;

    let rows = raw
        .as_array()
        .ok_or_else(|| format!("Strike klines unexpected payload for {symbol}"))?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(arr) = row.as_array() else { continue };
        if arr.len() < 11 {
            continue;
        }
        let open_ms = arr[0].as_i64().unwrap_or(0);
        let open = val_f64(&arr[1]);
        let high = val_f64(&arr[2]);
        let low = val_f64(&arr[3]);
        let close = val_f64(&arr[4]);
        if open_ms <= 0 || open <= 0.0 || close <= 0.0 {
            continue;
        }
        out.push(Candle {
            time: open_ms / 1000,
            open,
            high: high.max(open).max(close),
            low: low.min(open).min(close),
            close,
            volume: val_f64(&arr[5]).max(0.0),
            quote_volume: val_f64(&arr[7]).max(0.0),
            trades: arr[8].as_u64().unwrap_or(0),
            taker_buy_volume: val_f64(&arr[9]).max(0.0),
            global_volume: None,
        });
    }
    out.sort_by_key(|c| c.time);
    out.dedup_by_key(|c| c.time);
    Ok(out)
}

pub async fn fetch_all_tickers(
    client: &reqwest::Client,
    markets: &[MarketInfo],
) -> Result<HashMap<String, TickerSnapshot>, String> {
    let (tick_res, mark_res) = tokio::join!(
        client.get(format!("{STRIKE_REST}/ticker/24hr")).send(),
        client.get(format!("{STRIKE_REST}/markPrice")).send(),
    );

    let tick_val: Value = tick_res
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    let mark_val: Value = match mark_res {
        Ok(r) => r.json().await.unwrap_or(Value::Null),
        Err(_) => Value::Null,
    };

    let mut marks: HashMap<String, (f64, f64, f64)> = HashMap::new();
    if let Some(arr) = mark_val.as_array() {
        for m in arr {
            if let Some(s) = m.get("s").and_then(|v| v.as_str()) {
                marks.insert(
                    s.to_string(),
                    (val_f64(&m["p"]), val_f64(&m["i"]), val_f64(&m["r"])),
                );
            }
        }
    }

    let market_map: HashMap<&str, &MarketInfo> =
        markets.iter().map(|m| (m.symbol.as_str(), m)).collect();
    let now = chrono::Utc::now().timestamp();
    let mut out = HashMap::new();

    if let Some(arr) = tick_val.as_array() {
        for t in arr {
            let Some(sym) = t.get("symbol").and_then(|v| v.as_str()) else {
                continue;
            };
            let info = market_map.get(sym).copied();
            let base = info
                .map(|m| m.base_asset.as_str())
                .unwrap_or_else(|| sym.split('-').next().unwrap_or(sym));
            let last = val_f64(&t["lastPrice"]);
            let open = val_f64(&t["openPrice"]);
            let (mark_p, index_p, funding) = marks
                .get(sym)
                .copied()
                .map(|(p, i, r)| (Some(p), Some(i), Some(r)))
                .unwrap_or((None, None, None));
            let display_price = mark_p.filter(|p| *p > 0.0).unwrap_or(last);
            let change = if open > 0.0 {
                display_price - open
            } else {
                val_f64(&t["priceChange"])
            };
            let pct = if open > 0.0 {
                (change / open) * 100.0
            } else {
                val_f64(&t["priceChangePercent"])
            };
            let key = format!("strike:{sym}");
            out.insert(
                key.clone(),
                TickerSnapshot {
                    market_key: key,
                    provider: ProviderId::Strike,
                    symbol: sym.to_string(),
                    display_name: info
                        .map(|m| m.display_name.clone())
                        .unwrap_or_else(|| friendly_name(base)),
                    last_price: display_price,
                    open_24h: open,
                    high_24h: val_f64(&t["highPrice"]),
                    low_24h: val_f64(&t["lowPrice"]),
                    change_24h: change,
                    change_pct_24h: pct,
                    quote_volume_24h: val_f64(&t["quoteVolume"]),
                    mark_price: mark_p,
                    index_price: index_p,
                    funding_rate: funding,
                    price_decimals: info.map(|m| m.price_decimals).unwrap_or(4),
                    badge_color: badge_color_for_asset(base),
                    updated_at_sec: now,
                },
            );
        }
    }
    Ok(out)
}

#[derive(Debug, Clone)]
pub enum StrikeWsEvent {
    MarkUpdate {
        symbol: String,
        mark_price: f64,
        index_price: f64,
        funding_rate: f64,
    },
    KlineUpdate {
        symbol: String,
        interval: String,
        candle: Candle,
    },
    MiniTickerBatch(Vec<(String, f64, f64, f64)>),
    Connected(bool),
}

/// Spawns a persistent auto-reconnecting Strike Finance WebSocket stream (handles NDJSON batched frames).
pub fn spawn_strike_ws(
    symbol: String,
    interval: String,
    tx: mpsc::UnboundedSender<StrikeWsEvent>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut backoff_ms = 1000u64;
        loop {
            match tokio_tungstenite::connect_async(STRIKE_WS).await {
                Ok((ws_stream, _)) => {
                    backoff_ms = 1000;
                    let _ = tx.send(StrikeWsEvent::Connected(true));
                    let (mut write, mut read) = ws_stream.split();

                    let subs = [
                        serde_json::json!({"method": "subscribe", "channel": "markprice@1s", "symbol": &symbol, "id": 1}),
                        serde_json::json!({"method": "subscribe", "channel": format!("kline_{interval}"), "symbol": &symbol, "id": 2}),
                        serde_json::json!({"method": "subscribe", "channel": "!miniticker@arr", "id": 3}),
                        serde_json::json!({"method": "subscribe", "channel": "!markprice@arr", "id": 4}),
                    ];
                    for s in subs {
                        if write.send(Message::Text(s.to_string().into())).await.is_err() {
                            break;
                        }
                    }

                    let mut ping_iv = tokio::time::interval(std::time::Duration::from_secs(25));
                    let mut ping_id = 100u64;

                    loop {
                        tokio::select! {
                            _ = ping_iv.tick() => {
                                ping_id += 1;
                                let p = serde_json::json!({"method": "ping", "id": ping_id}).to_string();
                                if write.send(Message::Text(p.into())).await.is_err() {
                                    break;
                                }
                            }
                            msg = read.next() => {
                                match msg {
                                    Some(Ok(Message::Text(text))) => {
                                        for line in text.split('\n') {
                                            let trimmed = line.trim();
                                            if trimmed.is_empty() { continue; }
                                            if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                                                dispatch_strike_ws_val(&val, &tx);
                                            }
                                        }
                                    }
                                    Some(Ok(Message::Ping(p))) => {
                                        let _ = write.send(Message::Pong(p)).await;
                                    }
                                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                                    _ => {}
                                }
                            }
                        }
                    }
                    let _ = tx.send(StrikeWsEvent::Connected(false));
                }
                Err(_) => {
                    let _ = tx.send(StrikeWsEvent::Connected(false));
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(backoff_ms)).await;
            backoff_ms = (backoff_ms * 2).min(10_000);
        }
    })
}

fn dispatch_strike_ws_val(val: &Value, tx: &mpsc::UnboundedSender<StrikeWsEvent>) {
    if let Some(arr) = val.as_array() {
        let mut batch = Vec::new();
        for item in arr {
            match item.get("e").and_then(|v| v.as_str()) {
                Some("24hrMiniTicker") => {
                    if let Some(s) = item.get("s").and_then(|v| v.as_str()) {
                        batch.push((
                            s.to_string(),
                            val_f64(&item["c"]),
                            val_f64(&item["o"]),
                            val_f64(&item["q"]),
                        ));
                    }
                }
                Some("markPriceUpdate") => {
                    if let Some(s) = item.get("s").and_then(|v| v.as_str()) {
                        let _ = tx.send(StrikeWsEvent::MarkUpdate {
                            symbol: s.to_string(),
                            mark_price: val_f64(&item["p"]),
                            index_price: val_f64(&item["i"]),
                            funding_rate: val_f64(&item["r"]),
                        });
                    }
                }
                _ => {}
            }
        }
        if !batch.is_empty() {
            let _ = tx.send(StrikeWsEvent::MiniTickerBatch(batch));
        }
        return;
    }

    match val.get("e").and_then(|v| v.as_str()) {
        Some("markPriceUpdate") => {
            if let Some(s) = val.get("s").and_then(|v| v.as_str()) {
                let _ = tx.send(StrikeWsEvent::MarkUpdate {
                    symbol: s.to_string(),
                    mark_price: val_f64(&val["p"]),
                    index_price: val_f64(&val["i"]),
                    funding_rate: val_f64(&val["r"]),
                });
            }
        }
        Some("kline") => {
            if let (Some(s), Some(k)) = (val.get("s").and_then(|v| v.as_str()), val.get("k")) {
                let open = val_f64(&k["o"]);
                let close = val_f64(&k["c"]);
                if open > 0.0 && close > 0.0 {
                    let _ = tx.send(StrikeWsEvent::KlineUpdate {
                        symbol: s.to_string(),
                        interval: k["i"].as_str().unwrap_or("15m").to_string(),
                        candle: Candle {
                            time: k["t"].as_i64().unwrap_or(0) / 1000,
                            open,
                            high: val_f64(&k["h"]).max(open).max(close),
                            low: val_f64(&k["l"]).min(open).min(close),
                            close,
                            volume: val_f64(&k["v"]).max(0.0),
                            quote_volume: val_f64(&k["q"]).max(0.0),
                            taker_buy_volume: val_f64(&k["V"]).max(0.0),
                            trades: k["n"].as_u64().unwrap_or(0),
                            global_volume: None,
                        },
                    });
                }
            }
        }
        _ => {}
    }
}
