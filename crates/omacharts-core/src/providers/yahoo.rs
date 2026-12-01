use crate::types::{
    AssetClass, Candle, MarketInfo, ProviderId, TickerSnapshot, badge_color_for_asset,
    f64_ord::TickSize,
};
use serde_json::Value;

const YAHOO_CHART: &str = "https://query1.finance.yahoo.com/v8/finance/chart";
const YAHOO_SEARCH: &str = "https://query1.finance.yahoo.com/v1/finance/search";
const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/130.0.0.0 Safari/537.36";

fn yahoo_interval_and_range(tf: &str, limit: usize) -> (&'static str, &'static str) {
    let small = limit <= 30;
    match tf {
        "1m" => ("1m", if small { "1d" } else { "7d" }),
        "3m" | "5m" => ("5m", if small { "5d" } else { "60d" }),
        "15m" => ("15m", if small { "5d" } else { "60d" }),
        "30m" => ("30m", if small { "5d" } else { "60d" }),
        "1h" | "2h" | "4h" | "6h" | "8h" | "12h" => ("1h", if small { "5d" } else { "730d" }),
        "1d" | "3d" => ("1d", if small { "1mo" } else { "max" }),
        "1w" => ("1wk", if small { "3mo" } else { "max" }),
        "1M" => ("1mo", if small { "2y" } else { "max" }),
        _ => ("15m", if small { "5d" } else { "60d" }),
    }
}

/// Curated global TradFi starter catalog (Stocks, ETFs, Indices, Forex, Commodities, Bonds).
/// Any other ticker on Earth is searchable live via `search_markets`.
pub fn curated_tradfi_markets() -> Vec<MarketInfo> {
    let entries: &[(&str, &str, AssetClass, f64, u8)] = &[
        ("NVDA", "NVIDIA Corp.", AssetClass::Equity, 0.01, 2),
        ("AAPL", "Apple Inc.", AssetClass::Equity, 0.01, 2),
        ("TSLA", "Tesla Inc.", AssetClass::Equity, 0.01, 2),
        ("MSFT", "Microsoft Corp.", AssetClass::Equity, 0.01, 2),
        ("MSTR", "Strategy (MicroStrategy)", AssetClass::Equity, 0.01, 2),
        ("COIN", "Coinbase Global", AssetClass::Equity, 0.01, 2),
        ("SPY", "S&P 500 ETF", AssetClass::Equity, 0.01, 2),
        ("QQQ", "Nasdaq 100 ETF", AssetClass::Equity, 0.01, 2),
        ("^GSPC", "S&P 500 Index", AssetClass::Index, 0.01, 2),
        ("^IXIC", "Nasdaq Composite", AssetClass::Index, 0.01, 2),
        ("DX-Y.NYB", "US Dollar Index (DXY)", AssetClass::Index, 0.001, 3),
        ("^TNX", "US 10Y Treasury Yield", AssetClass::Index, 0.001, 3),
        ("GC=F", "Gold Futures", AssetClass::Commodity, 0.1, 2),
        ("SI=F", "Silver Futures", AssetClass::Commodity, 0.005, 3),
        ("CL=F", "WTI Crude Oil", AssetClass::Commodity, 0.01, 2),
        ("EURUSD=X", "EUR / USD Forex", AssetClass::Forex, 0.0001, 5),
        ("USDJPY=X", "USD / JPY Forex", AssetClass::Forex, 0.001, 3),
        ("GBPUSD=X", "GBP / USD Forex", AssetClass::Forex, 0.0001, 5),
    ];

    entries
        .iter()
        .map(|&(sym, name, class, tick, dec)| MarketInfo {
            provider: ProviderId::Yahoo,
            symbol: sym.to_string(),
            base_asset: sym.to_string(),
            quote_asset: "USD".to_string(),
            display_name: name.to_string(),
            asset_class: class,
            tick_size: TickSize(tick),
            price_decimals: dec,
            okx_volume_symbol: None,
            badge_color: badge_color_for_asset(sym),
        })
        .collect()
}

pub async fn search_markets(client: &reqwest::Client, query: &str) -> Result<Vec<MarketInfo>, String> {
    let url = format!(
        "{YAHOO_SEARCH}?q={}&quotesCount=15&newsCount=0",
        urlencoding::encode(query)
    );
    let raw: Value = client
        .get(&url)
        .header("User-Agent", UA)
        .send()
        .await
        .map_err(|e| format!("Yahoo search: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Yahoo search json: {e}"))?;

    let Some(quotes) = raw.get("quotes").and_then(|v| v.as_array()) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for q in quotes {
        let Some(sym) = q.get("symbol").and_then(|v| v.as_str()) else {
            continue;
        };
        let qtype = q.get("quoteType").and_then(|v| v.as_str()).unwrap_or("");
        let class = match qtype {
            "EQUITY" | "ETF" => AssetClass::Equity,
            "INDEX" => AssetClass::Index,
            "CURRENCY" => AssetClass::Forex,
            "FUTURE" => AssetClass::Commodity,
            "CRYPTOCURRENCY" => AssetClass::CryptoSpot,
            _ => continue,
        };
        let name = q
            .get("shortname")
            .or_else(|| q.get("longname"))
            .and_then(|v| v.as_str())
            .unwrap_or(sym);
        let (tick, dec) = match class {
            AssetClass::Forex => (0.0001, 5),
            _ => (0.01, 2),
        };
        out.push(MarketInfo {
            provider: ProviderId::Yahoo,
            symbol: sym.to_string(),
            base_asset: sym.to_string(),
            quote_asset: "USD".to_string(),
            display_name: name.to_string(),
            asset_class: class,
            tick_size: TickSize(tick),
            price_decimals: dec,
            okx_volume_symbol: None,
            badge_color: badge_color_for_asset(sym),
        });
    }
    Ok(out)
}

/// Lightweight quote fetch (`range=5d`, ~1-2 KB) for watchlists, widgets, and background alert polling.
pub async fn fetch_quote(
    client: &reqwest::Client,
    symbol: &str,
) -> Result<TickerSnapshot, String> {
    let url = format!(
        "{YAHOO_CHART}/{}?interval=1d&range=5d",
        urlencoding::encode(symbol)
    );
    let raw: Value = client
        .get(&url)
        .header("User-Agent", UA)
        .send()
        .await
        .map_err(|e| format!("Yahoo quote: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Yahoo quote json: {e}"))?;

    let result = raw
        .get("chart")
        .and_then(|c| c.get("result"))
        .and_then(|r| r.as_array())
        .and_then(|a| a.first())
        .ok_or_else(|| format!("Yahoo quote empty for {symbol}"))?;

    extract_snapshot(symbol, result)
        .ok_or_else(|| format!("Yahoo quote missing meta for {symbol}"))
}

pub async fn fetch_candles(
    client: &reqwest::Client,
    symbol: &str,
    interval: &str,
) -> Result<(Vec<Candle>, Option<TickerSnapshot>), String> {
    fetch_candles_window_with_limit(client, symbol, interval, 1500, None).await
}

pub async fn fetch_candles_window(
    client: &reqwest::Client,
    symbol: &str,
    interval: &str,
    end_time_ms: Option<i64>,
) -> Result<(Vec<Candle>, Option<TickerSnapshot>), String> {
    fetch_candles_window_with_limit(client, symbol, interval, 1500, end_time_ms).await
}

pub async fn fetch_candles_window_with_limit(
    client: &reqwest::Client,
    symbol: &str,
    interval: &str,
    limit: usize,
    end_time_ms: Option<i64>,
) -> Result<(Vec<Candle>, Option<TickerSnapshot>), String> {
    let (y_iv, y_range) = yahoo_interval_and_range(interval, limit);
    let url = if let Some(et_ms) = end_time_ms {
        let p2 = et_ms / 1000;
        let span_sec: i64 = match y_iv {
            "1m" => 6 * 86400,
            "5m" | "15m" | "30m" => 55 * 86400,
            "1h" => 365 * 86400,
            _ => 10 * 365 * 86400,
        };
        let p1 = (p2 - span_sec).max(0);
        format!(
            "{YAHOO_CHART}/{}?interval={y_iv}&period1={p1}&period2={p2}",
            urlencoding::encode(symbol)
        )
    } else {
        format!(
            "{YAHOO_CHART}/{}?interval={y_iv}&range={y_range}",
            urlencoding::encode(symbol)
        )
    };
    let raw: Value = client
        .get(&url)
        .header("User-Agent", UA)
        .send()
        .await
        .map_err(|e| format!("Yahoo chart: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Yahoo chart json: {e}"))?;

    let result = raw
        .get("chart")
        .and_then(|c| c.get("result"))
        .and_then(|r| r.as_array())
        .and_then(|a| a.first())
        .ok_or_else(|| format!("Yahoo chart empty for {symbol}"))?;

    let timestamps = result
        .get("timestamp")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let quote = result
        .get("indicators")
        .and_then(|i| i.get("quote"))
        .and_then(|q| q.as_array())
        .and_then(|a| a.first());

    let mut out = Vec::with_capacity(timestamps.len());
    if let Some(q) = quote {
        let opens = q.get("open").and_then(|v| v.as_array());
        let highs = q.get("high").and_then(|v| v.as_array());
        let lows = q.get("low").and_then(|v| v.as_array());
        let closes = q.get("close").and_then(|v| v.as_array());
        let vols = q.get("volume").and_then(|v| v.as_array());

        for i in 0..timestamps.len() {
            let t = timestamps[i].as_i64().unwrap_or(0);
            let o = opens.and_then(|a| a.get(i)).and_then(|v| v.as_f64());
            let h = highs.and_then(|a| a.get(i)).and_then(|v| v.as_f64());
            let l = lows.and_then(|a| a.get(i)).and_then(|v| v.as_f64());
            let c = closes.and_then(|a| a.get(i)).and_then(|v| v.as_f64());
            let v = vols
                .and_then(|a| a.get(i))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            if let (Some(open), Some(high), Some(low), Some(close)) = (o, h, l, c)
                && t > 0
                && open > 0.0
            {
                out.push(Candle {
                    time: t,
                    open,
                    high: high.max(open).max(close),
                    low: low.min(open).min(close),
                    close,
                    volume: v.max(0.0),
                    quote_volume: v.max(0.0) * close,
                    taker_buy_volume: if close >= open { v.max(0.0) } else { 0.0 },
                    trades: 0,
                    global_volume: Some(v.max(0.0)),
                });
            }
        }
    }
    out.sort_by_key(|c| c.time);
    out.dedup_by_key(|c| c.time);

    let snapshot = extract_snapshot(symbol, result);
    Ok((out, snapshot))
}

fn extract_snapshot(symbol: &str, result: &Value) -> Option<TickerSnapshot> {
    result.get("meta").and_then(|meta| {
        let price = meta.get("regularMarketPrice")?.as_f64()?;
        let prev = meta
            .get("chartPreviousClose")
            .or_else(|| meta.get("previousClose"))
            .and_then(|v| v.as_f64())
            .unwrap_or(price);
        let change = price - prev;
        let pct = if prev > 0.0 {
            (change / prev) * 100.0
        } else {
            0.0
        };
        let dec = if symbol.ends_with("=X") { 5 } else { 2 };
        Some(TickerSnapshot {
            market_key: format!("yahoo:{symbol}"),
            provider: ProviderId::Yahoo,
            symbol: symbol.to_string(),
            display_name: meta
                .get("shortName")
                .and_then(|v| v.as_str())
                .unwrap_or(symbol)
                .to_string(),
            last_price: price,
            open_24h: prev,
            high_24h: meta
                .get("regularMarketDayHigh")
                .and_then(|v| v.as_f64())
                .unwrap_or(price),
            low_24h: meta
                .get("regularMarketDayLow")
                .and_then(|v| v.as_f64())
                .unwrap_or(price),
            change_24h: change,
            change_pct_24h: pct,
            quote_volume_24h: meta
                .get("regularMarketVolume")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0)
                * price,
            mark_price: None,
            index_price: None,
            funding_rate: None,
            price_decimals: dec,
            badge_color: badge_color_for_asset(symbol),
            updated_at_sec: chrono::Utc::now().timestamp(),
        })
    })
}
