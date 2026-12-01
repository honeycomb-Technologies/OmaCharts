pub mod coinbase;
pub mod dydx;
pub mod geckoterminal;
pub mod hyperliquid;
pub mod kraken;
pub mod kucoin;
pub mod okx;
pub mod strike;
pub mod yahoo;

use crate::types::{
    AssetClass, Candle, MarketInfo, ProviderId, StrikePriceType, TickerSnapshot,
    badge_color_for_asset, f64_ord::TickSize, resample_candles, resolve_base_interval,
};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

const CATALOG_TTL: Duration = Duration::from_secs(20 * 60);
const CATALOG_PROVIDER_TIMEOUT: Duration = Duration::from_secs(5);
const TICKER_CACHE_TTL: Duration = Duration::from_secs(8);

struct CatalogState {
    entries: Arc<Vec<MarketInfo>>,
    fetched_at: Option<Instant>,
}

#[derive(Clone)]
pub struct MarketEngine {
    client: reqwest::Client,
    catalog: Arc<RwLock<CatalogState>>,
    catalog_refresh_lock: Arc<tokio::sync::Mutex<()>>,
    ticker_cache: Arc<RwLock<HashMap<String, (Instant, TickerSnapshot)>>>,
}

impl Default for MarketEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl MarketEngine {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(4))
            .timeout(Duration::from_secs(10))
            .pool_idle_timeout(Duration::from_secs(30))
            .tcp_keepalive(Duration::from_secs(30))
            .user_agent("OmaCharts/0.1")
            .build()
            .expect("HTTP client builds");
        let curated = Arc::new(yahoo::curated_tradfi_markets());
        Self {
            client,
            catalog: Arc::new(RwLock::new(CatalogState {
                entries: curated,
                fetched_at: None,
            })),
            catalog_refresh_lock: Arc::new(tokio::sync::Mutex::new(())),
            ticker_cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn client(&self) -> &reqwest::Client {
        &self.client
    }

    /// Returns the currently cached catalog immediately without any network I/O.
    pub fn cached_catalog(&self) -> Arc<Vec<MarketInfo>> {
        self.catalog
            .read()
            .map(|c| Arc::clone(&c.entries))
            .unwrap_or_else(|_| Arc::new(yahoo::curated_tradfi_markets()))
    }

    fn is_catalog_fresh(&self) -> bool {
        self.catalog
            .read()
            .ok()
            .and_then(|c| c.fetched_at.map(|t| t.elapsed() < CATALOG_TTL && c.entries.len() > 25))
            .unwrap_or(false)
    }

    /// Resolves a market key instantaneously from the in-memory catalog (or smart built-in defaults)
    /// without blocking on multi-exchange discovery HTTP requests.
    pub fn resolve_market_fast(&self, key: &str) -> MarketInfo {
        let cached = self.cached_catalog();
        Self::resolve_market_key(key, &cached)
    }

    /// Loads the combined free multi-market catalog across Strike, Hyperliquid, Kraken, Coinbase,
    /// OKX, Cardano DEXs (GeckoTerminal), and global TradFi (Yahoo Finance).
    /// Cached in memory for 20 minutes with single-flight coalescing and per-provider timeouts.
    pub async fn load_catalog(&self) -> Vec<MarketInfo> {
        if self.is_catalog_fresh() {
            return (*self.cached_catalog()).clone();
        }
        let _guard = self.catalog_refresh_lock.lock().await;
        if self.is_catalog_fresh() {
            return (*self.cached_catalog()).clone();
        }

        let (st, hl, kr, cb, gt_ada) = tokio::join!(
            tokio::time::timeout(CATALOG_PROVIDER_TIMEOUT, strike::fetch_markets(&self.client)),
            tokio::time::timeout(CATALOG_PROVIDER_TIMEOUT, hyperliquid::fetch_markets(&self.client)),
            tokio::time::timeout(CATALOG_PROVIDER_TIMEOUT, kraken::fetch_markets(&self.client)),
            tokio::time::timeout(CATALOG_PROVIDER_TIMEOUT, coinbase::fetch_markets(&self.client)),
            tokio::time::timeout(
                CATALOG_PROVIDER_TIMEOUT,
                geckoterminal::fetch_top_pools(&self.client, "cardano"),
            ),
        );

        let mut all = Vec::with_capacity(1024);
        let mut any_remote = false;
        if let Ok(Ok(list)) = st {
            any_remote = true;
            all.extend(list);
        }
        all.extend(yahoo::curated_tradfi_markets());
        if let Ok(Ok(list)) = gt_ada {
            any_remote = true;
            all.extend(list);
        }
        if let Ok(Ok(list)) = hl {
            any_remote = true;
            all.extend(list);
        }
        if let Ok(Ok(list)) = kr {
            any_remote = true;
            all.extend(list);
        }
        if let Ok(Ok(list)) = cb {
            any_remote = true;
            all.extend(list);
        }

        if any_remote
            && let Ok(mut state) = self.catalog.write()
        {
            state.entries = Arc::new(all.clone());
            state.fetched_at = Some(Instant::now());
        }
        all
    }

    /// Searches across both the local catalog AND live remote endpoints (Yahoo Finance + GeckoTerminal DEXs)
    /// so users can chart literally any global stock, ETF, FX pair, commodity, or on-chain Cardano/Solana token.
    pub async fn search_everywhere(&self, query: &str, catalog: &[MarketInfo]) -> Vec<MarketInfo> {
        let q = query.trim().to_ascii_lowercase();
        let mut results: Vec<MarketInfo> = catalog
            .iter()
            .filter(|m| {
                q.is_empty()
                    || m.symbol.to_ascii_lowercase().contains(&q)
                    || m.base_asset.to_ascii_lowercase().contains(&q)
                    || m.display_name.to_ascii_lowercase().contains(&q)
                    || m.provider.as_str().contains(&q)
            })
            .take(60)
            .cloned()
            .collect();

        if q.len() >= 2 {
            let (yh, gt) = tokio::join!(
                yahoo::search_markets(&self.client, query),
                geckoterminal::search_pools(&self.client, query, None),
            );
            let mut seen: std::collections::HashSet<String> =
                results.iter().map(|m| m.key()).collect();
            if let Ok(list) = yh {
                for m in list {
                    if seen.insert(m.key()) {
                        results.push(m);
                    }
                }
            }
            if let Ok(list) = gt {
                for m in list {
                    if seen.insert(m.key()) {
                        results.push(m);
                    }
                }
            }
        }
        results
    }

    /// Fetches OHLCV candles for any provider + native or custom timeframe, fusing OKX global
    /// perpetual volume onto Strike candles and seamlessly stitching pre-launch multi-year
    /// history (OKX / Yahoo Finance) whenever Strike reaches its inception timestamp.
    pub async fn fetch_candles(
        &self,
        market: &MarketInfo,
        timeframe: &str,
        strike_price_type: StrikePriceType,
        limit: usize,
        end_time_ms: Option<i64>,
    ) -> Result<Vec<Candle>, String> {
        self.fetch_candles_ex(market, timeframe, strike_price_type, limit, end_time_ms, true)
            .await
    }

    pub async fn fetch_candles_ex(
        &self,
        market: &MarketInfo,
        timeframe: &str,
        strike_price_type: StrikePriceType,
        limit: usize,
        end_time_ms: Option<i64>,
        allow_prelaunch_backfill: bool,
    ) -> Result<Vec<Candle>, String> {
        let (base_tf, factor) = resolve_base_interval(timeframe);
        let min_lim = if limit <= 30 { 16 } else { 100 };
        let base_limit = (limit * factor).clamp(min_lim, 4500);

        let mut bars = match market.provider {
            ProviderId::Strike => {
                let (st_res, okx_res) = tokio::join!(
                    strike::fetch_klines_paginated(
                        &self.client,
                        &market.symbol,
                        base_tf,
                        strike_price_type,
                        base_limit,
                        end_time_ms
                    ),
                    async {
                        if let Some(okx_sym) = &market.okx_volume_symbol {
                            okx::fetch_candles(
                                &self.client,
                                okx_sym,
                                base_tf,
                                base_limit.min(2400),
                                end_time_ms,
                            )
                            .await
                            .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    }
                );
                let mut primary = st_res.unwrap_or_default();
                okx::merge_global_volume(&mut primary, &okx_res);

                // If Strike hit its inception floor (fewer bars than requested), stitch earlier
                // pre-launch history seamlessly from OKX (crypto) or Yahoo Finance (TradFi)!
                if allow_prelaunch_backfill
                    && limit > 30
                    && primary.len() < base_limit.saturating_sub(200)
                {
                    let cutoff_sec = primary
                        .first()
                        .map(|c| c.time)
                        .or_else(|| end_time_ms.map(|ms| ms / 1000));
                    let remaining = (base_limit - primary.len()).max(600).min(2400);

                    let mut backfill: Vec<Candle> = Vec::new();
                    if let Some(okx_sym) = &market.okx_volume_symbol {
                        // Reuse already-fetched OKX bars earlier than cutoff first, then paginate deeper
                        if let Some(cut) = cutoff_sec {
                            backfill.extend(okx_res.iter().filter(|c| c.time < cut).cloned());
                        }
                        if backfill.len() < remaining {
                            let older_cursor_ms = backfill
                                .first()
                                .map(|c| c.time * 1000)
                                .or_else(|| cutoff_sec.map(|s| s * 1000));
                            if let Ok(more) = okx::fetch_candles(
                                &self.client,
                                okx_sym,
                                base_tf,
                                remaining,
                                older_cursor_ms,
                            )
                            .await
                            {
                                backfill.extend(more);
                            }
                        }
                    } else if let Some(y_sym) = strike::yahoo_backfill_symbol(&market.base_asset) {
                        if let Ok((yb, _)) = yahoo::fetch_candles_window(
                            &self.client,
                            y_sym,
                            base_tf,
                            cutoff_sec.map(|s| s * 1000),
                        )
                        .await
                        {
                            backfill.extend(yb);
                        }
                    }

                    if let Some(cut) = cutoff_sec {
                        backfill.retain(|c| c.time < cut);
                    }
                    if !backfill.is_empty() {
                        backfill.extend(primary);
                        backfill.sort_by_key(|c| c.time);
                        backfill.dedup_by_key(|c| c.time);
                        primary = backfill;
                    }
                }
                primary
            }
            ProviderId::Okx => {
                okx::fetch_candles(&self.client, &market.symbol, base_tf, base_limit, end_time_ms)
                    .await?
            }
            ProviderId::Hyperliquid => {
                hyperliquid::fetch_candles(
                    &self.client,
                    &market.symbol,
                    base_tf,
                    base_limit,
                    end_time_ms,
                )
                .await?
            }
            ProviderId::Kraken => kraken::fetch_candles(&self.client, &market.symbol, base_tf).await?,
            ProviderId::Coinbase => {
                coinbase::fetch_candles(
                    &self.client,
                    &market.symbol,
                    base_tf,
                    base_limit,
                    end_time_ms,
                )
                .await?
            }
            ProviderId::Kucoin => {
                kucoin::fetch_candles(
                    &self.client,
                    &market.symbol,
                    base_tf,
                    base_limit,
                    end_time_ms,
                )
                .await?
            }
            ProviderId::Dydx => {
                dydx::fetch_candles(
                    &self.client,
                    &market.symbol,
                    base_tf,
                    base_limit,
                    end_time_ms,
                )
                .await?
            }
            ProviderId::GeckoTerminal => {
                geckoterminal::fetch_candles(
                    &self.client,
                    &market.symbol,
                    base_tf,
                    base_limit,
                    end_time_ms,
                )
                .await?
            }
            ProviderId::Yahoo => {
                let (bars, _) = yahoo::fetch_candles_window_with_limit(
                    &self.client,
                    &market.symbol,
                    base_tf,
                    base_limit,
                    end_time_ms,
                )
                .await?;
                bars
            }
        };

        if factor > 1 {
            bars = resample_candles(&bars, timeframe);
            // The oldest bucket of a bounded base-interval fetch can start mid-candle; drop it
            // so live refreshes and scroll-back seams never overwrite a complete cached candle
            // with a partial OHLC bar.
            if bars.len() > 2 {
                bars.remove(0);
            }
        }
        Ok(bars)
    }

    /// Resolves a `provider:symbol` key into a `MarketInfo`, using the catalog if present or sensible defaults.
    pub fn resolve_market_key(key: &str, catalog: &[MarketInfo]) -> MarketInfo {
        if let Some(found) = catalog.iter().find(|m| m.key() == key) {
            return found.clone();
        }
        let (prov_str, sym) = key.split_once(':').unwrap_or(("strike", key));
        let provider = ProviderId::parse(prov_str).unwrap_or(ProviderId::Strike);
        let base = sym.split('-').next().unwrap_or(sym);
        let (tick, dec, friendly) = match base {
            "NIGHT" => (0.000001, 6, "Midnight"),
            "ADA" => (0.00001, 5, "Cardano"),
            "BTC" => (0.1, 1, "Bitcoin"),
            "SOL" => (0.01, 2, "Solana"),
            "ETH" => (0.01, 2, "Ethereum"),
            "XRP" => (0.0001, 4, "Ripple"),
            "SUI" => (0.0001, 4, "Sui"),
            "DOGE" => (0.00001, 5, "Dogecoin"),
            "HYPE" => (0.001, 3, "Hyperliquid"),
            "XAU" => (0.1, 2, "Gold"),
            "XAG" => (0.005, 3, "Silver"),
            _ => (0.01, 2, sym),
        };
        MarketInfo {
            provider,
            symbol: sym.to_string(),
            base_asset: base.to_string(),
            quote_asset: "USD".to_string(),
            display_name: if provider == ProviderId::Strike {
                friendly.to_string()
            } else {
                sym.to_string()
            },
            asset_class: match provider {
                ProviderId::Yahoo => AssetClass::Equity,
                ProviderId::GeckoTerminal => AssetClass::OnChainDex,
                ProviderId::Kraken | ProviderId::Coinbase | ProviderId::Kucoin => {
                    AssetClass::CryptoSpot
                }
                _ => AssetClass::CryptoPerp,
            },
            tick_size: TickSize(tick),
            price_decimals: dec,
            okx_volume_symbol: if provider == ProviderId::Strike {
                Some(format!("{base}-USDT-SWAP"))
            } else {
                None
            },
            badge_color: badge_color_for_asset(base),
        }
    }

    /// Fast parallel quote fetcher powering both Desktop Watchlist and the Android Home Screen Widget.
    /// Uses a short 8-second in-memory TTL cache and fetches all non-Strike markets concurrently.
    pub async fn fetch_widget_tickers(
        &self,
        market_keys: &[String],
        catalog: &[MarketInfo],
    ) -> Vec<TickerSnapshot> {
        let mut resolved: HashMap<String, TickerSnapshot> = HashMap::with_capacity(market_keys.len());
        let mut missing: Vec<String> = Vec::new();
        if let Ok(cache) = self.ticker_cache.read() {
            for key in market_keys {
                if let Some((at, snap)) = cache.get(key)
                    && at.elapsed() < TICKER_CACHE_TTL
                {
                    resolved.insert(key.clone(), snap.clone());
                } else {
                    missing.push(key.clone());
                }
            }
        } else {
            missing.extend(market_keys.iter().cloned());
        }

        if !missing.is_empty() {
            let has_strike = missing.iter().any(|k| k.starts_with("strike:"));
            let strike_fut = async {
                if has_strike {
                    strike::fetch_all_tickers(&self.client, catalog)
                        .await
                        .unwrap_or_default()
                } else {
                    HashMap::new()
                }
            };

            let non_strike_keys: Vec<String> = missing
                .iter()
                .filter(|k| !k.starts_with("strike:"))
                .cloned()
                .collect();

            let non_strike_futs = non_strike_keys.iter().map(|key| {
                let info = Self::resolve_market_key(key, catalog);
                let key_owned = key.clone();
                async move {
                    let snap = match info.provider {
                        ProviderId::Yahoo => yahoo::fetch_quote(&self.client, &info.symbol).await.ok(),
                        _ => self
                            .fetch_candles_ex(&info, "1h", StrikePriceType::Mark, 26, None, false)
                            .await
                            .ok()
                            .and_then(|bars| {
                                let last = bars.last()?;
                                let open = bars.first().map(|b| b.open).unwrap_or(last.open);
                                let change = last.close - open;
                                let pct = if open > 0.0 {
                                    (change / open) * 100.0
                                } else {
                                    0.0
                                };
                                let hi = bars.iter().map(|b| b.high).fold(f64::NEG_INFINITY, f64::max);
                                let lo = bars.iter().map(|b| b.low).fold(f64::INFINITY, f64::min);
                                let qv: f64 = bars.iter().map(|b| b.quote_volume).sum();
                                Some(TickerSnapshot {
                                    market_key: info.key(),
                                    provider: info.provider,
                                    symbol: info.symbol.clone(),
                                    display_name: info.display_name.clone(),
                                    last_price: last.close,
                                    open_24h: open,
                                    high_24h: hi,
                                    low_24h: lo,
                                    change_24h: change,
                                    change_pct_24h: pct,
                                    quote_volume_24h: qv,
                                    mark_price: None,
                                    index_price: None,
                                    funding_rate: None,
                                    price_decimals: info.price_decimals,
                                    badge_color: info.badge_color.clone(),
                                    updated_at_sec: chrono::Utc::now().timestamp(),
                                })
                            }),
                    };
                    (key_owned, snap)
                }
            });

            let (strike_map, non_strike_res) = tokio::join!(
                strike_fut,
                futures_util::future::join_all(non_strike_futs)
            );

            let now = Instant::now();
            if let Ok(mut cache) = self.ticker_cache.write() {
                for (k, snap) in &strike_map {
                    cache.insert(k.clone(), (now, snap.clone()));
                }
                for (k, snap_opt) in &non_strike_res {
                    if let Some(snap) = snap_opt {
                        cache.insert(k.clone(), (now, snap.clone()));
                    }
                }
            }
            for (k, snap) in strike_map {
                resolved.insert(k, snap);
            }
            for (k, snap_opt) in non_strike_res {
                if let Some(snap) = snap_opt {
                    resolved.insert(k, snap);
                }
            }
        }

        market_keys
            .iter()
            .filter_map(|k| resolved.get(k).cloned())
            .collect()
    }
}
