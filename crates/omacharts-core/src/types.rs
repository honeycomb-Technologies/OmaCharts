use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// All supported free keyless market data providers (+ optional BYO-key extensions).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderId {
    Strike,
    Hyperliquid,
    Kraken,
    Coinbase,
    Okx,
    Kucoin,
    Dydx,
    GeckoTerminal,
    Yahoo,
}

impl ProviderId {
    pub const ALL: &'static [ProviderId] = &[
        ProviderId::Strike,
        ProviderId::Hyperliquid,
        ProviderId::Kraken,
        ProviderId::Coinbase,
        ProviderId::Okx,
        ProviderId::Kucoin,
        ProviderId::Dydx,
        ProviderId::GeckoTerminal,
        ProviderId::Yahoo,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ProviderId::Strike => "strike",
            ProviderId::Hyperliquid => "hyperliquid",
            ProviderId::Kraken => "kraken",
            ProviderId::Coinbase => "coinbase",
            ProviderId::Okx => "okx",
            ProviderId::Kucoin => "kucoin",
            ProviderId::Dydx => "dydx",
            ProviderId::GeckoTerminal => "geckoterminal",
            ProviderId::Yahoo => "yahoo",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            ProviderId::Strike => "Strike Finance",
            ProviderId::Hyperliquid => "Hyperliquid",
            ProviderId::Kraken => "Kraken",
            ProviderId::Coinbase => "Coinbase",
            ProviderId::Okx => "OKX",
            ProviderId::Kucoin => "KuCoin",
            ProviderId::Dydx => "dYdX v4",
            ProviderId::GeckoTerminal => "GeckoTerminal DEX",
            ProviderId::Yahoo => "Yahoo Finance",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "strike" => Some(ProviderId::Strike),
            "hyperliquid" | "hl" => Some(ProviderId::Hyperliquid),
            "kraken" => Some(ProviderId::Kraken),
            "coinbase" | "cb" => Some(ProviderId::Coinbase),
            "okx" => Some(ProviderId::Okx),
            "kucoin" => Some(ProviderId::Kucoin),
            "dydx" => Some(ProviderId::Dydx),
            "geckoterminal" | "dex" => Some(ProviderId::GeckoTerminal),
            "yahoo" | "tradfi" => Some(ProviderId::Yahoo),
            _ => None,
        }
    }
}

impl fmt::Display for ProviderId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AssetClass {
    CryptoPerp,
    CryptoSpot,
    CardanoDex,
    OnChainDex,
    Equity,
    Index,
    Forex,
    Commodity,
}

impl AssetClass {
    pub fn label(self) -> &'static str {
        match self {
            AssetClass::CryptoPerp => "Perp",
            AssetClass::CryptoSpot => "Spot",
            AssetClass::CardanoDex => "Cardano DEX",
            AssetClass::OnChainDex => "DEX",
            AssetClass::Equity => "Stock/ETF",
            AssetClass::Index => "Index",
            AssetClass::Forex => "Forex",
            AssetClass::Commodity => "Commodity",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum StrikePriceType {
    #[default]
    Mark,
    Last,
    Index,
}

impl StrikePriceType {
    pub fn as_param(self) -> &'static str {
        match self {
            StrikePriceType::Mark => "mark",
            StrikePriceType::Last => "last",
            StrikePriceType::Index => "index",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum CandleStyle {
    #[default]
    Candles,
    HeikinAshi,
    Hollow,
    Line,
}

impl CandleStyle {
    pub fn short_label(self) -> &'static str {
        match self {
            CandleStyle::Candles => "Candles",
            CandleStyle::HeikinAshi => "Heikin Ashi",
            CandleStyle::Hollow => "Hollow",
            CandleStyle::Line => "Line",
        }
    }

    pub fn next(self) -> Self {
        match self {
            CandleStyle::Candles => CandleStyle::HeikinAshi,
            CandleStyle::HeikinAshi => CandleStyle::Hollow,
            CandleStyle::Hollow => CandleStyle::Line,
            CandleStyle::Line => CandleStyle::Candles,
        }
    }
}

/// Computes standard TradingView-exact Heikin Ashi OHLC candles while preserving timestamps and volume.
pub fn compute_heikin_ashi(candles: &[Candle]) -> Vec<Candle> {
    if candles.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(candles.len());
    let mut prev_open = 0.0_f64;
    let mut prev_close = 0.0_f64;
    for (i, c) in candles.iter().enumerate() {
        let ha_close = (c.open + c.high + c.low + c.close) / 4.0;
        let ha_open = if i == 0 {
            (c.open + c.close) / 2.0
        } else {
            (prev_open + prev_close) / 2.0
        };
        let ha_high = c.high.max(ha_open).max(ha_close);
        let ha_low = c.low.min(ha_open).min(ha_close);
        prev_open = ha_open;
        prev_close = ha_close;
        out.push(Candle {
            open: ha_open,
            high: ha_high,
            low: ha_low,
            close: ha_close,
            ..c.clone()
        });
    }
    out
}

/// Unique market identifier across all 9 providers (e.g. `strike:ADA-USD`, `yahoo:NVDA`, `geckoterminal:cardano:<pool>`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MarketInfo {
    pub provider: ProviderId,
    pub symbol: String,
    pub base_asset: String,
    pub quote_asset: String,
    pub display_name: String,
    pub asset_class: AssetClass,
    pub tick_size: f64_ord::TickSize,
    pub price_decimals: u8,
    /// Optional OKX perpetual swap ID for smooth global institutional VRVP volume fusion
    pub okx_volume_symbol: Option<String>,
    /// Optional hex brand color for Android Widget & Watchlist circular token icons
    pub badge_color: String,
}

pub mod f64_ord {
    use serde::{Deserialize, Serialize};
    use std::hash::{Hash, Hasher};

    #[derive(Debug, Clone, Copy, Serialize, Deserialize)]
    #[serde(transparent)]
    pub struct TickSize(pub f64);

    impl PartialEq for TickSize {
        fn eq(&self, other: &Self) -> bool {
            self.0.to_bits() == other.0.to_bits()
        }
    }
    impl Eq for TickSize {}
    impl Hash for TickSize {
        fn hash<H: Hasher>(&self, state: &mut H) {
            self.0.to_bits().hash(state);
        }
    }
}

impl MarketInfo {
    pub fn key(&self) -> String {
        format!("{}:{}", self.provider.as_str(), self.symbol)
    }

    pub fn tick(&self) -> f64 {
        self.tick_size.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Candle {
    /// Unix timestamp in seconds (UTC, bar open)
    pub time: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
    pub quote_volume: f64,
    pub taker_buy_volume: f64,
    pub trades: u64,
    /// Optional aligned deep institutional volume (OKX) for smooth VRVP on thinner DEX/Strike books
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub global_volume: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TickerSnapshot {
    pub market_key: String,
    pub provider: ProviderId,
    pub symbol: String,
    pub display_name: String,
    pub last_price: f64,
    pub open_24h: f64,
    pub high_24h: f64,
    pub low_24h: f64,
    pub change_24h: f64,
    pub change_pct_24h: f64,
    pub quote_volume_24h: f64,
    pub mark_price: Option<f64>,
    pub index_price: Option<f64>,
    pub funding_rate: Option<f64>,
    pub price_decimals: u8,
    pub badge_color: String,
    pub updated_at_sec: i64,
}

/// Supported native Strike intervals (any other valid interval like `2m`, `10m`, `45m`, `5d` is resampled).
pub const NATIVE_STRIKE_TIMEFRAMES: &[&str] = &[
    "1m", "3m", "5m", "15m", "30m", "1h", "2h", "4h", "6h", "8h", "12h", "1d", "3d", "1w", "1M",
];

/// Full TradingView-style standard interval catalog grouped by unit.
pub const STANDARD_MINUTE_TIMEFRAMES: &[&str] = &["1m", "2m", "3m", "5m", "10m", "15m", "30m", "45m"];
pub const STANDARD_HOUR_TIMEFRAMES: &[&str] = &["1h", "2h", "3h", "4h", "6h", "8h", "12h"];
pub const STANDARD_DAY_TIMEFRAMES: &[&str] = &["1d", "3d", "1w", "1M"];

pub const DEFAULT_PINNED_TIMEFRAMES: &[&str] = &["1m", "5m", "15m", "1h", "4h", "1d"];

pub fn is_standard_timeframe(tf: &str) -> bool {
    STANDARD_MINUTE_TIMEFRAMES.contains(&tf)
        || STANDARD_HOUR_TIMEFRAMES.contains(&tf)
        || STANDARD_DAY_TIMEFRAMES.contains(&tf)
}

pub fn normalize_timeframe(raw: &str) -> Option<String> {
    let trimmed: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    if trimmed.len() < 2 {
        return None;
    }
    let raw_unit = trimmed.chars().last()?;
    let unit = match raw_unit {
        'm' => 'm',
        'M' => 'M',
        'h' | 'H' => 'h',
        'd' | 'D' => 'd',
        'w' | 'W' => 'w',
        _ => return None,
    };
    let num: i64 = trimmed[..trimmed.len() - 1].parse().ok()?;
    if !(1..=1440).contains(&num) {
        return None;
    }
    let canonical = format!("{num}{unit}");
    parse_timeframe_seconds(&canonical).map(|_| canonical)
}

pub fn format_interval_label(tf: &str) -> String {
    let s = tf.trim();
    if s.len() < 2 {
        return s.to_string();
    }
    let Some(unit) = s.chars().last() else {
        return s.to_string();
    };
    let Ok(num) = s[..s.len() - 1].parse::<i64>() else {
        return s.to_string();
    };
    let plural = num != 1;
    match unit {
        'm' => if plural { format!("{num} minutes") } else { "1 minute".into() },
        'h' => if plural { format!("{num} hours") } else { "1 hour".into() },
        'd' => if plural { format!("{num} days") } else { "1 day".into() },
        'w' => if plural { format!("{num} weeks") } else { "1 week".into() },
        'M' => if plural { format!("{num} months") } else { "1 month".into() },
        _ => s.to_string(),
    }
}

pub fn sort_timeframes_chronologically(tfs: &mut Vec<String>) {
    let mut normalized: Vec<String> = tfs
        .iter()
        .filter_map(|t| normalize_timeframe(t))
        .collect();
    normalized.sort_by(|a, b| {
        let sa = parse_timeframe_seconds(a).unwrap_or(i64::MAX);
        let sb = parse_timeframe_seconds(b).unwrap_or(i64::MAX);
        sa.cmp(&sb).then_with(|| a.cmp(b))
    });
    normalized.dedup();
    *tfs = normalized;
}

pub fn parse_timeframe_seconds(tf: &str) -> Option<i64> {
    let s = tf.trim();
    if s.len() < 2 {
        return None;
    }
    let unit = s.chars().last()?;
    let num: i64 = s[..s.len() - 1].parse().ok()?;
    if num < 1 || num > 1440 {
        return None;
    }
    let mult = match unit {
        'm' => 60,
        'h' => 3600,
        'd' => 86_400,
        'w' => 604_800,
        'M' => 2_592_000,
        _ => return None,
    };
    Some(num * mult)
}

pub fn resolve_base_interval(tf: &str) -> (&'static str, usize) {
    for &native in NATIVE_STRIKE_TIMEFRAMES {
        if native == tf {
            return (native, 1);
        }
    }
    let target = parse_timeframe_seconds(tf).unwrap_or(900);
    for &cand in NATIVE_STRIKE_TIMEFRAMES.iter().rev() {
        if cand == "1M" {
            continue;
        }
        if let Some(sec) = parse_timeframe_seconds(cand)
            && sec <= target
            && target % sec == 0
        {
            return (cand, (target / sec) as usize);
        }
    }
    ("1m", (target / 60).max(1) as usize)
}

/// Computes the canonical UTC bar-open timestamp for any standard or custom timeframe
/// (`1m`..`1d`, custom `2m`/`7m`/`45m`/`3h`/`5d`, Monday-aligned `1w`, and calendar-aligned `1M`).
pub fn align_bar_open(ts_sec: i64, tf: &str) -> Option<i64> {
    let trimmed = tf.trim();
    if trimmed == "1M" {
        use chrono::{Datelike, TimeZone, Utc};
        let dt = Utc.timestamp_opt(ts_sec, 0).single()?;
        let start = Utc.with_ymd_and_hms(dt.year(), dt.month(), 1, 0, 0, 0).single()?;
        return Some(start.timestamp());
    }
    let step = parse_timeframe_seconds(trimmed)?;
    if trimmed.ends_with('w') {
        // Jan 1 1970 was Thursday; Monday 00:00 UTC is offset by 4 days (345,600s) from epoch mod 7d.
        const MON_OFFSET: i64 = 4 * 86_400;
        let shifted = ts_sec - MON_OFFSET;
        return Some(shifted.div_euclid(step) * step + MON_OFFSET);
    }
    Some(ts_sec.div_euclid(step) * step)
}

/// Computes the exact UTC bar-close timestamp for the candle active at `now_sec`
/// across all standard and custom timeframes.
pub fn next_bar_close(now_sec: i64, tf: &str) -> Option<i64> {
    let trimmed = tf.trim();
    if trimmed == "1M" {
        use chrono::{Datelike, TimeZone, Utc};
        let dt = Utc.timestamp_opt(now_sec, 0).single()?;
        let (ny, nm) = if dt.month() == 12 {
            (dt.year() + 1, 1)
        } else {
            (dt.year(), dt.month() + 1)
        };
        let next = Utc.with_ymd_and_hms(ny, nm, 1, 0, 0, 0).single()?;
        return Some(next.timestamp());
    }
    let step = parse_timeframe_seconds(trimmed)?;
    let open = align_bar_open(now_sec, trimmed)?;
    Some(open + step)
}

pub fn resample_candles(candles: &[Candle], target_tf: &str) -> Vec<Candle> {
    if parse_timeframe_seconds(target_tf).is_none() {
        return candles.to_vec();
    }
    let mut buckets: BTreeMap<i64, Candle> = BTreeMap::new();
    for c in candles {
        let Some(t) = align_bar_open(c.time, target_tf) else {
            continue;
        };
        buckets
            .entry(t)
            .and_modify(|prev| {
                prev.high = prev.high.max(c.high);
                prev.low = prev.low.min(c.low);
                prev.close = c.close;
                prev.volume += c.volume;
                prev.quote_volume += c.quote_volume;
                prev.taker_buy_volume += c.taker_buy_volume;
                prev.trades += c.trades;
                if let Some(gv) = c.global_volume {
                    prev.global_volume = Some(prev.global_volume.unwrap_or(0.0) + gv);
                }
            })
            .or_insert_with(|| Candle {
                time: t,
                ..c.clone()
            });
    }
    buckets.into_values().collect()
}

pub fn tick_size_to_decimals(tick: f64) -> u8 {
    if !tick.is_finite() || tick <= 0.0 {
        return 4;
    }
    if tick >= 1.0 {
        return 0;
    }
    let formatted = format!("{tick:.10}");
    let trimmed = formatted.trim_end_matches('0');
    match trimmed.find('.') {
        Some(dot) => (trimmed.len() - dot - 1).min(8) as u8,
        None => 0,
    }
}

pub fn badge_color_for_asset(base: &str) -> String {
    match base.to_ascii_uppercase().as_str() {
        "BTC" | "XBT" => "#F7931A",
        "ADA" => "#0033AD",
        "NIGHT" => "#1E293B",
        "SOL" => "#9945FF",
        "ETH" => "#627EEA",
        "XRP" => "#23292F",
        "SUI" => "#4DA2FF",
        "DOGE" => "#C2A633",
        "HYPE" => "#2DD4BF",
        "NVDA" => "#76B900",
        "TSLA" => "#E31937",
        "AAPL" => "#A3AAAE",
        "SPY" | "QQQ" | "NAS100" | "SP500" => "#2563EB",
        "XAU" | "GC=F" => "#EAB308",
        "XAG" | "SI=F" => "#94A3B8",
        "SNEK" | "MIN" => "#10B981",
        _ => "#A855F7",
    }
    .to_string()
}

pub fn format_price(price: f64, decimals: u8) -> String {
    if !price.is_finite() {
        return "—".to_string();
    }
    let d = decimals as usize;
    let formatted = format!("{price:.d$}");
    // Insert thousands separators on integer part
    let (int_part, frac_part) = match formatted.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (formatted.as_str(), None),
    };
    let neg = int_part.starts_with('-');
    let digits = if neg { &int_part[1..] } else { int_part };
    let mut with_commas = String::with_capacity(digits.len() + digits.len() / 3 + 2);
    if neg {
        with_commas.push('-');
    }
    for (idx, ch) in digits.chars().enumerate() {
        let rem = digits.len() - idx;
        if idx > 0 && rem % 3 == 0 {
            with_commas.push(',');
        }
        with_commas.push(ch);
    }
    if let Some(frac) = frac_part {
        with_commas.push('.');
        with_commas.push_str(frac);
    }
    with_commas
}

pub fn format_compact(val: f64) -> String {
    if !val.is_finite() {
        return "—".to_string();
    }
    let abs = val.abs();
    if abs >= 1e9 {
        format!("{:.2}B", val / 1e9)
    } else if abs >= 1e6 {
        format!("{:.2}M", val / 1e6)
    } else if abs >= 1e3 {
        format!("{:.2}K", val / 1e3)
    } else if abs >= 1.0 {
        format!("{val:.2}")
    } else {
        format!("{val:.4}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chronological_sort_interleaves_custom_between_standard() {
        let mut tfs = vec![
            "1d".to_string(),
            "7m".to_string(),
            "15m".to_string(),
            "1m".to_string(),
            "45m".to_string(),
            "90m".to_string(),
            "2h".to_string(),
            "1h".to_string(),
            "2d".to_string(),
            "5m".to_string(),
            "1M".to_string(),
            "1w".to_string(),
            "3d".to_string(),
            "7m".to_string(), // duplicate
        ];
        sort_timeframes_chronologically(&mut tfs);
        assert_eq!(
            tfs,
            vec!["1m", "5m", "7m", "15m", "45m", "1h", "90m", "2h", "1d", "2d", "3d", "1w", "1M"]
        );
    }

    #[test]
    fn normalize_and_label_timeframes() {
        assert_eq!(normalize_timeframe(" 4H "), Some("4h".to_string()));
        assert_eq!(normalize_timeframe("1M"), Some("1M".to_string()));
        assert_eq!(normalize_timeframe("7m"), Some("7m".to_string()));
        assert_eq!(normalize_timeframe("0m"), None);
        assert_eq!(format_interval_label("1m"), "1 minute");
        assert_eq!(format_interval_label("7m"), "7 minutes");
        assert_eq!(format_interval_label("1h"), "1 hour");
        assert_eq!(format_interval_label("4h"), "4 hours");
        assert_eq!(format_interval_label("1d"), "1 day");
        assert_eq!(format_interval_label("1w"), "1 week");
        assert_eq!(format_interval_label("1M"), "1 month");
    }
}
