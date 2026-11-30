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
use std::time::Duration;

#[derive(Clone)]
pub struct MarketEngine {
    client: reqwest::Client,
}

impl Default for MarketEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl MarketEngine {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(12))
            .user_agent("OmaCharts/0.1")
            .build()
            .expect("HTTP client builds");
        Self { client }
    }

    pub fn client(&self) -> &reqwest::Client {
        &self.client
    }

    /// Loads the combined free multi-market catalog across Strike, Hyperliquid, Kraken, Coinbase,
    /// OKX, Cardano DEXs (GeckoTerminal), and global TradFi (Yahoo Finance).
    pub async fn load_catalog(&self) -> Vec<MarketInfo> {
        let (st, hl, kr, cb, gt_ada) = tokio::join!(
            strike::fetch_markets(&self.client),
            hyperliquid::fetch_markets(&self.client),
            kraken::fetch_markets(&self.client),
            coinbase::fetch_markets(&self.client),
            geckoterminal::fetch_top_pools(&self.client, "cardano"),
        );

        let mut all = Vec::new();
        if let Ok(list) = st {
            all.extend(list);
        }
        all.extend(yahoo::curated_tradfi_markets());
        if let Ok(list) = gt_ada {
            all.extend(list);
        }
        if let Ok(list) = hl {
            all.extend(list);
        }
        if let Ok(list) = kr {
            all.extend(list);
        }
        if let Ok(list) = cb {
            all.extend(list);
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
                if limit > 30 && primary.len() < base_limit.saturating_sub(200) {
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
                let (bars, _) = yahoo::fetch_candles_window(
                    &self.client,
                    &market.symbol,
                    base_tf,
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
        let (tick, dec) = match base {
            "NIGHT" => (0.000001, 6),
            "ADA" => (0.00001, 5),
            "BTC" => (0.1, 1),
            _ => (0.01, 2),
        };
        MarketInfo {
            provider,
            symbol: sym.to_string(),
            base_asset: base.to_string(),
            quote_asset: "USD".to_string(),
            display_name: sym.to_string(),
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
    pub async fn fetch_widget_tickers(
        &self,
        market_keys: &[String],
        catalog: &[MarketInfo],
    ) -> Vec<TickerSnapshot> {
        let has_strike = market_keys.iter().any(|k| k.starts_with("strike:"));
        let strike_map: HashMap<String, TickerSnapshot> = if has_strike {
            strike::fetch_all_tickers(&self.client, catalog)
                .await
                .unwrap_or_default()
        } else {
            HashMap::new()
        };

        let mut out = Vec::with_capacity(market_keys.len());
        for key in market_keys {
            if let Some(snap) = strike_map.get(key) {
                out.push(snap.clone());
                continue;
            }
            let info = Self::resolve_market_key(key, catalog);
            match info.provider {
                ProviderId::Yahoo => {
                    if let Ok((_, Some(snap))) =
                        yahoo::fetch_candles(&self.client, &info.symbol, "1d").await
                    {
                        out.push(snap);
                    }
                }
                _ => {
                    if let Ok(bars) = self
                        .fetch_candles(&info, "1h", StrikePriceType::Mark, 26, None)
                        .await
                        && let Some(last) = bars.last()
                    {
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
                        out.push(TickerSnapshot {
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
                        });
                    }
                }
            }
        }
        out
    }
}
