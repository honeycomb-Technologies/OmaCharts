use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::{jlong, jstring};
use omacharts_core::alerts::{
    AlertEvalContext, AlertRuntimeMap, AlertStatus, AlertTriggerLog, evaluate_alerts_for_context,
    send_alert_webhook,
};
use omacharts_core::db::{OmaDb, PriceAlert};
use omacharts_core::drawings::Drawing;
use omacharts_core::indicators::extras::{
    compute_adx, compute_atr_pane, compute_bollinger, compute_cvd, compute_ichimoku,
    compute_keltner, compute_macd, compute_psar, compute_rsi_pane, compute_sma_series,
    compute_squeeze, compute_stoch_rsi_pane, compute_supertrend, compute_vwap,
};
use omacharts_core::indicators::vmc::compute_vmc_cipher_b;
use omacharts_core::indicators::{IndicatorConfig, math::compute_ema_series};
use omacharts_core::providers::MarketEngine;
use omacharts_core::sync::{PairingPayload, sync_with_peer};
use omacharts_core::types::{
    Candle, ProviderId, StrikePriceType, TickerSnapshot, next_bar_close, parse_timeframe_seconds,
};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

const INITIAL_MOBILE_BARS: usize = 1_800;
const MAX_MOBILE_BARS: usize = 50_000;

static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
static ENGINE: OnceLock<MarketEngine> = OnceLock::new();
static ALERT_RUNTIME: OnceLock<Mutex<AlertRuntimeMap>> = OnceLock::new();
static DB_POOL: OnceLock<Mutex<HashMap<String, Arc<Mutex<OmaDb>>>>> = OnceLock::new();
static LOADED_DEPTH: OnceLock<Mutex<HashMap<String, usize>>> = OnceLock::new();
static CATALOG_WARMING: AtomicBool = AtomicBool::new(false);

fn alert_rt() -> &'static Mutex<AlertRuntimeMap> {
    ALERT_RUNTIME.get_or_init(|| Mutex::new(AlertRuntimeMap::new()))
}

fn rt() -> &'static tokio::runtime::Runtime {
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("Tokio runtime")
    })
}

fn engine() -> &'static MarketEngine {
    ENGINE.get_or_init(MarketEngine::new)
}

fn db_handle(db_path: &str) -> Result<Arc<Mutex<OmaDb>>, omacharts_core::db::DbError> {
    let pool = DB_POOL.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = pool.lock()
        && let Some(existing) = guard.get(db_path)
    {
        return Ok(Arc::clone(existing));
    }
    let opened = Arc::new(Mutex::new(OmaDb::open(Path::new(db_path))?));
    if let Ok(mut guard) = pool.lock() {
        return Ok(Arc::clone(
            guard.entry(db_path.to_string()).or_insert_with(|| Arc::clone(&opened)),
        ));
    }
    Ok(opened)
}

fn with_db<T>(db_path: &str, f: impl FnOnce(&mut OmaDb) -> T) -> Option<T> {
    let handle = db_handle(db_path).ok()?;
    let mut guard = handle.lock().ok()?;
    Some(f(&mut guard))
}

fn session_depth(session_key: &str) -> usize {
    LOADED_DEPTH
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .ok()
        .and_then(|m| m.get(session_key).copied())
        .unwrap_or(INITIAL_MOBILE_BARS)
        .clamp(INITIAL_MOBILE_BARS, MAX_MOBILE_BARS)
}

fn bump_session_depth(session_key: &str, min_bars: usize) -> usize {
    let target = min_bars.clamp(INITIAL_MOBILE_BARS, MAX_MOBILE_BARS);
    if let Ok(mut m) = LOADED_DEPTH.get_or_init(|| Mutex::new(HashMap::new())).lock() {
        let entry = m.entry(session_key.to_string()).or_insert(INITIAL_MOBILE_BARS);
        if target > *entry {
            *entry = target;
        }
        return *entry;
    }
    target
}

fn warm_catalog_async() {
    if CATALOG_WARMING
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
    {
        rt().spawn(async {
            let _ = engine().load_catalog().await;
            CATALOG_WARMING.store(false, Ordering::Release);
        });
    }
}

fn prefetch_logo_detached(logo_dir: std::path::PathBuf, info: omacharts_core::types::MarketInfo) {
    if omacharts_core::logos::cached_logo_path(&logo_dir, &info.base_asset).is_some() {
        return;
    }
    rt().spawn(async move {
        let _ = omacharts_core::logos::ensure_official_logo(engine().client(), &logo_dir, &info)
            .await;
    });
}

fn parse_price_type(raw: &str) -> StrikePriceType {
    match raw.trim().to_ascii_lowercase().as_str() {
        "last" => StrikePriceType::Last,
        "index" => StrikePriceType::Index,
        _ => StrikePriceType::Mark,
    }
}

#[derive(Serialize)]
struct NamedSeriesJson {
    id: String,
    period: usize,
    color: String,
    line_width: f32,
    visible: bool,
    values: Vec<Option<f64>>,
}

#[derive(Serialize)]
struct BollingerJson {
    basis: Vec<Option<f64>>,
    upper: Vec<Option<f64>>,
    lower: Vec<Option<f64>>,
}

#[derive(Serialize)]
struct VwapJson {
    vwap: Vec<Option<f64>>,
    upper_1: Vec<Option<f64>>,
    lower_1: Vec<Option<f64>>,
    upper_2: Vec<Option<f64>>,
    lower_2: Vec<Option<f64>>,
}

#[derive(Serialize)]
struct SupertrendJson {
    line: Vec<Option<f64>>,
    bullish: Vec<bool>,
    flip: Vec<Option<bool>>,
}

#[derive(Serialize)]
struct IchimokuJson {
    tenkan: Vec<Option<f64>>,
    kijun: Vec<Option<f64>>,
    span_a: Vec<Option<f64>>,
    span_b: Vec<Option<f64>>,
    chikou: Vec<Option<f64>>,
    displacement: usize,
}

#[derive(Serialize)]
struct PsarPointJson {
    price: f64,
    uptrend: bool,
}

#[derive(Serialize)]
struct KeltnerJson {
    basis: Vec<Option<f64>>,
    upper: Vec<Option<f64>>,
    lower: Vec<Option<f64>>,
}

#[derive(Serialize)]
struct RsiPaneJson {
    rsi: Vec<Option<f64>>,
    ma: Vec<Option<f64>>,
}

#[derive(Serialize)]
struct MacdJson {
    macd: Vec<Option<f64>>,
    signal: Vec<Option<f64>>,
    hist: Vec<Option<f64>>,
}

#[derive(Serialize)]
struct StochRsiJson {
    k: Vec<Option<f64>>,
    d: Vec<Option<f64>>,
}

#[derive(Serialize)]
struct SqueezeJson {
    val: Vec<Option<f64>>,
    sqz_on: Vec<bool>,
}

#[derive(Serialize)]
struct AdxJson {
    adx: Vec<Option<f64>>,
    di_plus: Vec<Option<f64>>,
    di_minus: Vec<Option<f64>>,
}

#[derive(Serialize)]
struct CvdJson {
    cvd: Vec<Option<f64>>,
    bar_delta: Vec<f64>,
}

#[derive(Serialize)]
struct ChartBundleJson {
    market_key: String,
    provider: String,
    display_name: String,
    timeframe: String,
    price_type: String,
    price_decimals: u8,
    tick_size: f64,
    bar_step_sec: i64,
    next_bar_close_sec: i64,
    candles: Vec<Candle>,
    heikin_ashi: Vec<Candle>,
    indicators: IndicatorConfig,
    emas: Vec<NamedSeriesJson>,
    smas: Vec<NamedSeriesJson>,
    bollinger: BollingerJson,
    vwap: VwapJson,
    supertrend: SupertrendJson,
    ichimoku: IchimokuJson,
    psar: Vec<Option<PsarPointJson>>,
    keltner: KeltnerJson,
    vmc: omacharts_core::indicators::vmc::VmcResult,
    rsi_pane: RsiPaneJson,
    macd: MacdJson,
    stoch_rsi: StochRsiJson,
    squeeze: SqueezeJson,
    atr: Vec<Option<f64>>,
    adx: AdxJson,
    cvd: CvdJson,
    drawings: Vec<Drawing>,
    alerts: Vec<PriceAlert>,
    alert_logs: Vec<AlertTriggerLog>,
    triggered_alerts: Vec<AlertTriggerLog>,
    theme_preset: String,
    custom_accent: Option<String>,
}

/// Core JSON entrypoint for the native Android RemoteViews Home Screen Watchlist Widget.
pub fn fetch_widget_tickers_json(db_path: &str) -> String {
    let keys: Vec<String> = with_db(db_path, |db| {
        db.load_watchlist("widget")
            .map(|items| items.into_iter().map(|w| w.market_key).collect())
            .ok()
    })
    .flatten()
    .unwrap_or_else(|| {
        vec![
            "strike:BTC-USD".into(),
            "strike:ADA-USD".into(),
            "strike:NIGHT-USD".into(),
            "strike:SOL-USD".into(),
        ]
    });

    warm_catalog_async();
    let logo_dir = omacharts_core::logos::logo_cache_dir_for_db(Path::new(db_path));
    let tickers: Vec<TickerSnapshot> = rt().block_on(async {
        let eng = engine();
        let catalog = eng.cached_catalog();
        for k in &keys {
            let info = MarketEngine::resolve_market_key(k, &catalog);
            prefetch_logo_detached(logo_dir.clone(), info);
        }
        eng.fetch_widget_tickers(&keys, &catalog).await
    });

    serde_json::to_string(&tickers).unwrap_or_else(|_| "[]".into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MobileFetchMode {
    /// `before_ts == -2`: cache-only local SQLite load + indicator compute (zero network I/O).
    CacheOnly,
    /// `before_ts == -1`: lightweight live tick poll (16 bars).
    LiveTick,
    /// `before_ts == 0`: initial or full refresh (smart delta when SQLite cache is warm).
    InitialOrRefresh,
    /// `before_ts > 0`: deep historical scrollback pagination before `end_time_ms`.
    Scrollback(i64),
}

fn resolve_mobile_fetch_mode(before_ts: i64) -> MobileFetchMode {
    if before_ts > 0 {
        let end_ms = if before_ts < 100_000_000_000 {
            before_ts * 1000 - 1
        } else {
            before_ts - 1
        };
        MobileFetchMode::Scrollback(end_ms)
    } else if before_ts == -2 {
        MobileFetchMode::CacheOnly
    } else if before_ts < 0 {
        MobileFetchMode::LiveTick
    } else {
        MobileFetchMode::InitialOrRefresh
    }
}

#[cfg(test)]
fn resolve_mobile_fetch_window(before_ts: i64) -> (usize, Option<i64>) {
    match resolve_mobile_fetch_mode(before_ts) {
        MobileFetchMode::CacheOnly => (0, None),
        MobileFetchMode::LiveTick => (16, None),
        MobileFetchMode::InitialOrRefresh => (1500, None),
        MobileFetchMode::Scrollback(end_ms) => (1500, Some(end_ms)),
    }
}

/// Fetches full desktop-parity chart bundle (SQLite cached+stitched candles, enabled indicators,
/// SQLite drawings, and price alerts) with optional `before_ts` modes:
/// - `before_ts == -2`: instant local cache-only load + indicator recompute (zero network I/O)
/// - `before_ts == -1`: lightweight 16-bar live tick poll
/// - `before_ts == 0`: smart initial/gap-fill refresh
/// - `before_ts > 0`: deep history pagination before Unix timestamp `before_ts`
pub fn fetch_chart_bundle_json(
    db_path: &str,
    market_key: &str,
    timeframe: &str,
    price_type_raw: &str,
    before_ts: i64,
) -> String {
    let price_type = parse_price_type(price_type_raw);
    let mode = resolve_mobile_fetch_mode(before_ts);
    let eng = engine();
    warm_catalog_async();

    let info = eng.resolve_market_fast(market_key);
    let logo_dir = omacharts_core::logos::logo_cache_dir_for_db(Path::new(db_path));
    prefetch_logo_detached(logo_dir, info.clone());

    let cache_tf = if info.provider == ProviderId::Strike {
        format!("{timeframe}:{}", price_type.as_param())
    } else {
        timeframe.to_string()
    };
    let session_key = format!("{market_key}|{cache_tf}");
    let now_sec = chrono::Utc::now().timestamp();
    let bar_step_sec = parse_timeframe_seconds(timeframe).unwrap_or(900).max(60);

    // Check existing cache bounds cheaply (index-only query) to avoid redundant 1500-bar + backfill fetches
    let cache_bounds = with_db(db_path, |db| {
        db.cached_candle_bounds(market_key, &cache_tf).ok().flatten()
    })
    .flatten();

    let fetched: Vec<Candle> = match mode {
        MobileFetchMode::CacheOnly => Vec::new(),
        MobileFetchMode::LiveTick => rt()
            .block_on(eng.fetch_candles_ex(&info, timeframe, price_type, 16, None, false))
            .unwrap_or_default(),
        MobileFetchMode::InitialOrRefresh => {
            let (fetch_limit, allow_backfill) = match cache_bounds {
                Some((_, max_t, count)) if count >= 400 => {
                    let missing_bars = ((now_sec - max_t).max(0) / bar_step_sec) as usize + 24;
                    if missing_bars < 1_200 {
                        (missing_bars.clamp(24, 1_200), false)
                    } else {
                        (1_500, false)
                    }
                }
                Some((_, _, count)) => (1_500, count < 400),
                None => (1_500, true),
            };
            rt().block_on(eng.fetch_candles_ex(
                &info,
                timeframe,
                price_type,
                fetch_limit,
                None,
                allow_backfill,
            ))
            .unwrap_or_default()
        }
        MobileFetchMode::Scrollback(end_ms) => {
            let cur_depth = session_depth(&session_key);
            let existing_cnt = cache_bounds.map(|(_, _, c)| c).unwrap_or(0);
            bump_session_depth(&session_key, cur_depth.max(existing_cnt).saturating_add(1_500));
            rt().block_on(eng.fetch_candles_ex(
                &info,
                timeframe,
                price_type,
                1_500,
                Some(end_ms),
                true,
            ))
            .unwrap_or_default()
        }
    };

    let load_limit = session_depth(&session_key);

    let (candles, indicators, drawings, mut alerts, mut alert_logs, theme_cfg) = with_db(
        db_path,
        |db| {
            if !fetched.is_empty() {
                let _ = db.cache_candles(market_key, &cache_tf, &fetched);
            }
            let cached = db
                .load_cached_candles(market_key, &cache_tf, load_limit)
                .unwrap_or_default();
            let ws = db.load_workspace().unwrap_or_default();
            let dr = db.load_drawings(market_key).unwrap_or_default();
            let al = db
                .load_active_alerts_for_market(market_key)
                .unwrap_or_default();
            let logs = db.load_alert_logs(100).unwrap_or_default();
            (cached, ws.indicators, dr, al, logs, ws.theme)
        },
    )
    .unwrap_or_else(|| {
        (
            fetched,
            IndicatorConfig::default(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            omacharts_core::db::ThemeConfig::default(),
        )
    });

    // Heikin-Ashi is computed lazily on Android only when the Heikin-Ashi candle style is active,
    // cutting candle JSON serialization & JNI transfer size in half for standard candlestick charts.
    let heikin_ashi: Vec<Candle> = Vec::new();

    let emas: Vec<NamedSeriesJson> = indicators
        .emas
        .iter()
        .map(|cfg| NamedSeriesJson {
            id: cfg.id.clone(),
            period: cfg.period,
            color: cfg.color.clone(),
            line_width: cfg.line_width,
            visible: cfg.visible,
            values: if cfg.visible {
                compute_ema_series(&candles, cfg)
            } else {
                Vec::new()
            },
        })
        .collect();

    let smas: Vec<NamedSeriesJson> = indicators
        .smas
        .iter()
        .map(|cfg| NamedSeriesJson {
            id: cfg.id.clone(),
            period: cfg.period,
            color: cfg.color.clone(),
            line_width: cfg.line_width,
            visible: cfg.visible,
            values: if cfg.visible {
                compute_sma_series(&candles, cfg)
            } else {
                Vec::new()
            },
        })
        .collect();

    // Only compute heavy optional indicators when enabled so mobile stays blazingly fast
    let bb = if indicators.bollinger.enabled {
        compute_bollinger(&candles, &indicators.bollinger)
    } else {
        Default::default()
    };
    let vw = if indicators.vwap.enabled {
        compute_vwap(&candles, &indicators.vwap)
    } else {
        Default::default()
    };
    let st = if indicators.supertrend.enabled {
        compute_supertrend(&candles, &indicators.supertrend)
    } else {
        Default::default()
    };
    let ichi = if indicators.ichimoku.enabled {
        compute_ichimoku(&candles, &indicators.ichimoku)
    } else {
        Default::default()
    };
    let psar = if indicators.psar.enabled {
        compute_psar(&candles, &indicators.psar)
            .into_iter()
            .map(|opt| opt.map(|(price, uptrend)| PsarPointJson { price, uptrend }))
            .collect()
    } else {
        Vec::new()
    };
    let kelt = if indicators.keltner.enabled {
        compute_keltner(&candles, &indicators.keltner)
    } else {
        Default::default()
    };
    let vmc = if indicators.vmc.enabled {
        compute_vmc_cipher_b(&candles, &indicators.vmc)
    } else {
        Default::default()
    };
    let rsi = if indicators.rsi_pane.enabled {
        compute_rsi_pane(&candles, &indicators.rsi_pane)
    } else {
        Default::default()
    };
    let macd = if indicators.macd.enabled {
        compute_macd(&candles, &indicators.macd)
    } else {
        Default::default()
    };
    let stoch = if indicators.stoch_rsi_pane.enabled {
        compute_stoch_rsi_pane(&candles, &indicators.stoch_rsi_pane)
    } else {
        Default::default()
    };
    let sqz = if indicators.squeeze.enabled {
        compute_squeeze(&candles, &indicators.squeeze)
    } else {
        Default::default()
    };
    let atr = if indicators.atr.enabled {
        compute_atr_pane(&candles, &indicators.atr)
    } else {
        Vec::new()
    };
    let adx = if indicators.adx.enabled {
        compute_adx(&candles, &indicators.adx)
    } else {
        Default::default()
    };
    let cvd = if indicators.cvd.enabled {
        compute_cvd(&candles)
    } else {
        Default::default()
    };

    let theme_preset = serde_json::to_value(theme_cfg.preset)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| "lavender-plum".into());

    let next_bar_close_sec =
        next_bar_close(now_sec, timeframe).unwrap_or(now_sec + bar_step_sec);

    // Live alarm evaluation for this market (skipped on cache-only local renders & scrollback)
    let mut triggered_alerts: Vec<AlertTriggerLog> = Vec::new();
    if matches!(mode, MobileFetchMode::LiveTick | MobileFetchMode::InitialOrRefresh)
        && !alerts.is_empty()
        && let Some(live_price) = candles.last().map(|c| c.close)
        && live_price > 0.0
    {
        let ema_pairs: Vec<(omacharts_core::indicators::EmaConfig, Vec<Option<f64>>)> = indicators
            .emas
            .iter()
            .zip(emas.iter())
            .filter(|(c, s)| c.visible && !s.values.is_empty())
            .map(|(c, s)| (c.clone(), s.values.clone()))
            .collect();
        let vmc_ref = (!vmc.bars.is_empty()).then_some(&vmc);
        let st_ref = (!st.line.is_empty()).then_some(&st);
        let eval_ctx = AlertEvalContext {
            market_key,
            timeframe: Some(timeframe),
            live_price,
            now_sec,
            price_decimals: info.price_decimals,
            candles: &candles,
            drawings: &drawings,
            indicators: &indicators,
            vmc_result: vmc_ref,
            vrvp_profile: None,
            ema_series: &ema_pairs,
            supertrend: st_ref,
        };
        let fired = if let Ok(mut rt_map) = alert_rt().lock() {
            evaluate_alerts_for_context(&alerts, &eval_ctx, &mut rt_map)
        } else {
            Vec::new()
        };
        if !fired.is_empty() {
            let mut webhooks: Vec<(String, AlertTriggerLog)> = Vec::new();
            with_db(db_path, |db| {
                for ev in fired {
                    if let Some(a) = alerts.iter_mut().find(|x| x.id == ev.alert_id) {
                        a.status = ev.next_status;
                        a.enabled = ev.next_status == AlertStatus::Active;
                        a.triggered_at = Some(now_sec);
                        a.trigger_count = a.trigger_count.saturating_add(1);
                        a.last_trigger_price = Some(ev.trigger_price);
                        a.last_trigger_bar_time = Some(ev.bar_time);
                        a.updated_at = now_sec;
                        if !a.webhook_url.trim().is_empty() {
                            webhooks.push((a.webhook_url.clone(), ev.log.clone()));
                        }
                        let _ = db.upsert_alert(a);
                    }
                    let _ = db.insert_alert_log(&ev.log);
                    alert_logs.insert(0, ev.log.clone());
                    triggered_alerts.push(ev.log);
                }
            });
            for (wh, log) in webhooks {
                rt().spawn(async move {
                    let _ = send_alert_webhook(engine().client(), &wh, &log).await;
                });
            }
            if alert_logs.len() > 100 {
                alert_logs.truncate(100);
            }
        }
    }

    let res = ChartBundleJson {
        market_key: market_key.to_string(),
        provider: info.provider.as_str().to_string(),
        display_name: info.display_name.clone(),
        timeframe: timeframe.to_string(),
        price_type: price_type.as_param().to_string(),
        price_decimals: info.price_decimals,
        tick_size: info.tick(),
        bar_step_sec,
        next_bar_close_sec,
        candles,
        heikin_ashi,
        indicators,
        emas,
        smas,
        bollinger: BollingerJson {
            basis: bb.basis,
            upper: bb.upper,
            lower: bb.lower,
        },
        vwap: VwapJson {
            vwap: vw.vwap,
            upper_1: vw.upper_1,
            lower_1: vw.lower_1,
            upper_2: vw.upper_2,
            lower_2: vw.lower_2,
        },
        supertrend: SupertrendJson {
            line: st.line,
            bullish: st.bullish,
            flip: st.flip,
        },
        ichimoku: IchimokuJson {
            tenkan: ichi.tenkan,
            kijun: ichi.kijun,
            span_a: ichi.span_a,
            span_b: ichi.span_b,
            chikou: ichi.chikou,
            displacement: ichi.displacement,
        },
        psar,
        keltner: KeltnerJson {
            basis: kelt.basis,
            upper: kelt.upper,
            lower: kelt.lower,
        },
        vmc,
        rsi_pane: RsiPaneJson {
            rsi: rsi.rsi,
            ma: rsi.ma,
        },
        macd: MacdJson {
            macd: macd.macd,
            signal: macd.signal,
            hist: macd.hist,
        },
        stoch_rsi: StochRsiJson {
            k: stoch.k,
            d: stoch.d,
        },
        squeeze: SqueezeJson {
            val: sqz.val,
            sqz_on: sqz.sqz_on,
        },
        atr,
        adx: AdxJson {
            adx: adx.adx,
            di_plus: adx.di_plus,
            di_minus: adx.di_minus,
        },
        cvd: CvdJson {
            cvd: cvd.cvd,
            bar_delta: cvd.bar_delta,
        },
        drawings,
        alerts,
        alert_logs,
        triggered_alerts,
        theme_preset,
        custom_accent: theme_cfg.custom_accent,
    };

    serde_json::to_string(&res).unwrap_or_else(|_| "{}".into())
}

/// Atomically persists the full Desktop-compatible `IndicatorConfig` into local SQLite workspace.
pub fn save_indicator_config_json(db_path: &str, config_json: &str) -> String {
    let parsed: Result<IndicatorConfig, _> = serde_json::from_str(config_json);
    let Ok(mut cfg) = parsed else {
        return r#"{"ok":false,"error":"Invalid IndicatorConfig JSON"}"#.into();
    };
    cfg.vrvp.row_count = cfg.vrvp.row_count.clamp(8, 500);
    cfg.vrvp.ticks_per_row = cfg.vrvp.ticks_per_row.clamp(1, 100_000);
    cfg.vrvp.rows_v2 = true;
    cfg.vrvp.rows_v3 = true;
    cfg.vrvp.rows_v4 = true;
    with_db(db_path, |db| {
        let mut ws = db.load_workspace().unwrap_or_default();
        ws.indicators = cfg;
        ws.updated_at = chrono::Utc::now().timestamp();
        match db.save_workspace(&ws) {
            Ok(()) => r#"{"ok":true}"#.into(),
            Err(e) => serde_json::json!({ "ok": false, "error": e.to_string() }).to_string(),
        }
    })
    .unwrap_or_else(|| r#"{"ok":false,"error":"Failed to open SQLite database"}"#.into())
}

/// Upserts ANY Desktop-compatible `Drawing` JSON (all 15 geometries!) directly into SQLite.
pub fn upsert_drawing_json(db_path: &str, drawing_json: &str) -> String {
    let parsed: Result<Drawing, _> = serde_json::from_str(drawing_json);
    let Ok(mut drawing) = parsed else {
        return r#"{"ok":false,"error":"Invalid Drawing JSON"}"#.into();
    };
    drawing.updated_at = chrono::Utc::now().timestamp();
    with_db(db_path, |db| match db.upsert_drawing(&drawing) {
        Ok(()) => serde_json::json!({ "ok": true, "id": drawing.id }).to_string(),
        Err(e) => serde_json::json!({ "ok": false, "error": e.to_string() }).to_string(),
    })
    .unwrap_or_else(|| r#"{"ok":false,"error":"Failed to open SQLite database"}"#.into())
}

/// Clears all drawings for a market in local SQLite (tombstones sync to Desktop).
pub fn clear_drawings_json(db_path: &str, market_key: &str) -> String {
    with_db(db_path, |db| match db.clear_drawings_for_market(market_key) {
        Ok(()) => r#"{"ok":true}"#.into(),
        Err(_) => r#"{"ok":false}"#.into(),
    })
    .unwrap_or_else(|| r#"{"ok":false}"#.into())
}

/// Soft-deletes a single drawing by id in local SQLite.
pub fn delete_drawing_json(db_path: &str, drawing_id: &str) -> String {
    with_db(db_path, |db| match db.soft_delete_drawing(drawing_id) {
        Ok(()) => r#"{"ok":true}"#.into(),
        Err(_) => r#"{"ok":false}"#.into(),
    })
    .unwrap_or_else(|| r#"{"ok":false}"#.into())
}

/// Upserts a Price / Drawing / Indicator Alert (synced with Desktop).
pub fn upsert_alert_json(db_path: &str, alert_json: &str) -> String {
    let Ok(mut alert) = serde_json::from_str::<PriceAlert>(alert_json) else {
        return r#"{"ok":false,"error":"Invalid PriceAlert JSON"}"#.into();
    };
    alert.updated_at = chrono::Utc::now().timestamp();
    if let Ok(mut map) = alert_rt().lock() {
        map.remove(&alert.id);
    }
    with_db(db_path, |db| match db.upsert_alert(&alert) {
        Ok(()) => r#"{"ok":true}"#.into(),
        Err(_) => r#"{"ok":false}"#.into(),
    })
    .unwrap_or_else(|| r#"{"ok":false}"#.into())
}

pub fn delete_alert_json(db_path: &str, alert_id: &str) -> String {
    if let Ok(mut map) = alert_rt().lock() {
        map.remove(alert_id);
    }
    with_db(db_path, |db| match db.soft_delete_alert(alert_id) {
        Ok(()) => r#"{"ok":true}"#.into(),
        Err(_) => r#"{"ok":false}"#.into(),
    })
    .unwrap_or_else(|| r#"{"ok":false}"#.into())
}

pub fn clear_alert_logs_json(db_path: &str) -> String {
    with_db(db_path, |db| match db.clear_alert_logs() {
        Ok(()) => r#"{"ok":true}"#.into(),
        Err(_) => r#"{"ok":false}"#.into(),
    })
    .unwrap_or_else(|| r#"{"ok":false}"#.into())
}

#[derive(Serialize)]
struct AlertsStateJson {
    alerts: Vec<PriceAlert>,
    logs: Vec<AlertTriggerLog>,
}

pub fn load_alerts_state_json(db_path: &str) -> String {
    let state = with_db(db_path, |db| AlertsStateJson {
        alerts: db.load_active_alerts().unwrap_or_default(),
        logs: db.load_alert_logs(120).unwrap_or_default(),
    })
    .unwrap_or(AlertsStateJson {
        alerts: Vec::new(),
        logs: Vec::new(),
    });
    serde_json::to_string(&state).unwrap_or_else(|_| r#"{"alerts":[],"logs":[]}"#.into())
}

/// Evaluates all armed Price & Drawing alarms across all markets using live tickers
/// (called from background WatchlistRefreshWorker so alarms fire even when the app is closed!).
pub fn poll_background_alerts_json(db_path: &str) -> String {
    let Some((mut alerts, ws)) = with_db(db_path, |db| {
        (
            db.load_active_alerts().unwrap_or_default(),
            db.load_workspace().unwrap_or_default(),
        )
    }) else {
        return "[]".into();
    };
    let market_keys: Vec<String> = alerts
        .iter()
        .filter(|a| !a.deleted && a.enabled && a.effective_status() == AlertStatus::Active)
        .map(|a| a.market_key.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    if market_keys.is_empty() {
        return "[]".into();
    }
    let now_sec = chrono::Utc::now().timestamp();
    warm_catalog_async();

    let snaps = rt().block_on(async {
        let eng = engine();
        let catalog = eng.cached_catalog();
        eng.fetch_widget_tickers(&market_keys, &catalog).await
    });

    let mut fired_logs = Vec::new();
    let mut webhooks: Vec<(String, AlertTriggerLog)> = Vec::new();
    with_db(db_path, |db| {
        for snap in &snaps {
            if snap.last_price <= 0.0 {
                continue;
            }
            let drawings = db.load_drawings(&snap.market_key).unwrap_or_default();
            let ctx = AlertEvalContext {
                market_key: &snap.market_key,
                timeframe: None,
                live_price: snap.last_price,
                now_sec,
                price_decimals: snap.price_decimals,
                candles: &[],
                drawings: &drawings,
                indicators: &ws.indicators,
                vmc_result: None,
                vrvp_profile: None,
                ema_series: &[],
                supertrend: None,
            };
            let events = if let Ok(mut rt_map) = alert_rt().lock() {
                evaluate_alerts_for_context(&alerts, &ctx, &mut rt_map)
            } else {
                Vec::new()
            };
            for ev in events {
                if let Some(a) = alerts.iter_mut().find(|x| x.id == ev.alert_id) {
                    a.status = ev.next_status;
                    a.enabled = ev.next_status == AlertStatus::Active;
                    a.triggered_at = Some(now_sec);
                    a.trigger_count = a.trigger_count.saturating_add(1);
                    a.last_trigger_price = Some(ev.trigger_price);
                    a.last_trigger_bar_time = Some(ev.bar_time);
                    a.updated_at = now_sec;
                    if !a.webhook_url.trim().is_empty() {
                        webhooks.push((a.webhook_url.clone(), ev.log.clone()));
                    }
                    let _ = db.upsert_alert(a);
                }
                let _ = db.insert_alert_log(&ev.log);
                fired_logs.push(ev.log);
            }
        }
    });

    for (wh, log) in webhooks {
        rt().spawn(async move {
            let _ = send_alert_webhook(engine().client(), &wh, &log).await;
        });
    }

    serde_json::to_string(&fired_logs).unwrap_or_else(|_| "[]".into())
}

/// Pairs with Omarchy Desktop via scanned QR URI (`omacharts://pair?...`) and immediately runs SQLite delta sync.
pub fn pair_and_sync_json(db_path: &str, qr_uri: &str) -> String {
    let Some(pairing) = PairingPayload::from_qr_uri(qr_uri) else {
        return r#"{"ok":false,"error":"Invalid OmaCharts QR pairing URI"}"#.into();
    };
    let Ok(db) = OmaDb::open(Path::new(db_path)) else {
        return r#"{"ok":false,"error":"Failed to open SQLite database"}"#.into();
    };
    let _ = db.set_kv(
        "paired_peer",
        &serde_json::to_string(&pairing).unwrap_or_default(),
    );
    let since: i64 = db
        .get_kv("last_sync_ts")
        .ok()
        .flatten()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);

    match rt().block_on(sync_with_peer(engine().client(), &pairing, &db, since)) {
        Ok(server_ts) => {
            let _ = db.set_kv("last_sync_ts", &server_ts.to_string());
            format!(r#"{{"ok":true,"serverTime":{server_ts}}}"#)
        }
        Err(err) => serde_json::json!({ "ok": false, "error": err }).to_string(),
    }
}

/// Updates the Android Widget token list in local SQLite (and marks updated_at for Desktop sync).
pub fn set_widget_tokens_json(db_path: &str, keys_csv: &str) -> String {
    let keys: Vec<String> = keys_csv
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    with_db(db_path, |db| match db.replace_watchlist("widget", &keys) {
        Ok(()) => r#"{"ok":true}"#.into(),
        Err(_) => r#"{"ok":false}"#.into(),
    })
    .unwrap_or_else(|| r#"{"ok":false}"#.into())
}

pub fn get_widget_tokens_json(db_path: &str) -> String {
    let keys: Vec<String> = with_db(db_path, |db| {
        db.load_watchlist("widget")
            .map(|items| items.into_iter().map(|w| w.market_key).collect())
            .ok()
    })
    .flatten()
    .unwrap_or_else(|| {
        vec![
            "strike:BTC-USD".into(),
            "strike:ADA-USD".into(),
            "strike:NIGHT-USD".into(),
            "strike:SOL-USD".into(),
        ]
    });
    serde_json::to_string(&keys).unwrap_or_else(|_| "[]".into())
}

pub fn search_markets_json(query: &str) -> String {
    let results = rt().block_on(async {
        let eng = engine();
        let catalog = eng.load_catalog().await;
        eng.search_everywhere(query, &catalog).await
    });
    serde_json::to_string(&results).unwrap_or_else(|_| "[]".into())
}

fn jstr(env: &mut JNIEnv, s: JString) -> String {
    env.get_string(&s).map(|v| v.into()).unwrap_or_default()
}

fn to_jstr(env: &mut JNIEnv, s: &str) -> jstring {
    env.new_string(s)
        .map(|v| v.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_omacharts_android_nativebridge_OmaCoreBridge_fetchWidgetTickers(
    mut env: JNIEnv,
    _class: JClass,
    db_path: JString,
) -> jstring {
    let path = jstr(&mut env, db_path);
    let out = fetch_widget_tickers_json(&path);
    to_jstr(&mut env, &out)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_omacharts_android_nativebridge_OmaCoreBridge_fetchChartBundle(
    mut env: JNIEnv,
    _class: JClass,
    db_path: JString,
    market_key: JString,
    timeframe: JString,
    price_type: JString,
    before_ts: jlong,
) -> jstring {
    let path = jstr(&mut env, db_path);
    let key = jstr(&mut env, market_key);
    let tf = jstr(&mut env, timeframe);
    let pt = jstr(&mut env, price_type);
    let out = fetch_chart_bundle_json(&path, &key, &tf, &pt, before_ts);
    to_jstr(&mut env, &out)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_omacharts_android_nativebridge_OmaCoreBridge_saveIndicatorConfig(
    mut env: JNIEnv,
    _class: JClass,
    db_path: JString,
    config_json: JString,
) -> jstring {
    let path = jstr(&mut env, db_path);
    let json = jstr(&mut env, config_json);
    let out = save_indicator_config_json(&path, &json);
    to_jstr(&mut env, &out)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_omacharts_android_nativebridge_OmaCoreBridge_upsertDrawing(
    mut env: JNIEnv,
    _class: JClass,
    db_path: JString,
    drawing_json: JString,
) -> jstring {
    let path = jstr(&mut env, db_path);
    let json = jstr(&mut env, drawing_json);
    let out = upsert_drawing_json(&path, &json);
    to_jstr(&mut env, &out)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_omacharts_android_nativebridge_OmaCoreBridge_clearDrawings(
    mut env: JNIEnv,
    _class: JClass,
    db_path: JString,
    market_key: JString,
) -> jstring {
    let path = jstr(&mut env, db_path);
    let key = jstr(&mut env, market_key);
    let out = clear_drawings_json(&path, &key);
    to_jstr(&mut env, &out)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_omacharts_android_nativebridge_OmaCoreBridge_deleteDrawing(
    mut env: JNIEnv,
    _class: JClass,
    db_path: JString,
    drawing_id: JString,
) -> jstring {
    let path = jstr(&mut env, db_path);
    let id = jstr(&mut env, drawing_id);
    let out = delete_drawing_json(&path, &id);
    to_jstr(&mut env, &out)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_omacharts_android_nativebridge_OmaCoreBridge_upsertAlert(
    mut env: JNIEnv,
    _class: JClass,
    db_path: JString,
    alert_json: JString,
) -> jstring {
    let path = jstr(&mut env, db_path);
    let json = jstr(&mut env, alert_json);
    let out = upsert_alert_json(&path, &json);
    to_jstr(&mut env, &out)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_omacharts_android_nativebridge_OmaCoreBridge_deleteAlert(
    mut env: JNIEnv,
    _class: JClass,
    db_path: JString,
    alert_id: JString,
) -> jstring {
    let path = jstr(&mut env, db_path);
    let id = jstr(&mut env, alert_id);
    let out = delete_alert_json(&path, &id);
    to_jstr(&mut env, &out)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_omacharts_android_nativebridge_OmaCoreBridge_loadAlertsState(
    mut env: JNIEnv,
    _class: JClass,
    db_path: JString,
) -> jstring {
    let path = jstr(&mut env, db_path);
    let out = load_alerts_state_json(&path);
    to_jstr(&mut env, &out)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_omacharts_android_nativebridge_OmaCoreBridge_clearAlertLogs(
    mut env: JNIEnv,
    _class: JClass,
    db_path: JString,
) -> jstring {
    let path = jstr(&mut env, db_path);
    let out = clear_alert_logs_json(&path);
    to_jstr(&mut env, &out)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_omacharts_android_nativebridge_OmaCoreBridge_pollBackgroundAlerts(
    mut env: JNIEnv,
    _class: JClass,
    db_path: JString,
) -> jstring {
    let path = jstr(&mut env, db_path);
    let out = poll_background_alerts_json(&path);
    to_jstr(&mut env, &out)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_omacharts_android_nativebridge_OmaCoreBridge_pairAndSync(
    mut env: JNIEnv,
    _class: JClass,
    db_path: JString,
    qr_uri: JString,
) -> jstring {
    let path = jstr(&mut env, db_path);
    let uri = jstr(&mut env, qr_uri);
    let out = pair_and_sync_json(&path, &uri);
    to_jstr(&mut env, &out)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_omacharts_android_nativebridge_OmaCoreBridge_setWidgetTokens(
    mut env: JNIEnv,
    _class: JClass,
    db_path: JString,
    keys_csv: JString,
) -> jstring {
    let path = jstr(&mut env, db_path);
    let csv = jstr(&mut env, keys_csv);
    let out = set_widget_tokens_json(&path, &csv);
    to_jstr(&mut env, &out)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_omacharts_android_nativebridge_OmaCoreBridge_getWidgetTokens(
    mut env: JNIEnv,
    _class: JClass,
    db_path: JString,
) -> jstring {
    let path = jstr(&mut env, db_path);
    let out = get_widget_tokens_json(&path);
    to_jstr(&mut env, &out)
}

pub fn ensure_logos_json(db_path: &str, keys_csv: &str) -> String {
    let logo_dir = omacharts_core::logos::logo_cache_dir_for_db(Path::new(db_path));
    let keys: Vec<String> = keys_csv
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .take(25)
        .collect();
    if keys.is_empty() {
        return r#"{"ok":true,"cached":0}"#.into();
    }
    let count = rt().block_on(async {
        let eng = engine();
        let mut set = tokio::task::JoinSet::new();
        for k in &keys {
            let info = eng.resolve_market_fast(k);
            let dir = logo_dir.clone();
            set.spawn(async move {
                omacharts_core::logos::ensure_official_logo(engine().client(), &dir, &info)
                    .await
                    .is_some()
            });
        }
        let mut ok_count = 0usize;
        while let Some(res) = set.join_next().await {
            if matches!(res, Ok(true)) {
                ok_count += 1;
            }
        }
        ok_count
    });
    format!(r#"{{"ok":true,"cached":{count}}}"#)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_omacharts_android_nativebridge_OmaCoreBridge_ensureLogos(
    mut env: JNIEnv,
    _class: JClass,
    db_path: JString,
    keys_csv: JString,
) -> jstring {
    let path = jstr(&mut env, db_path);
    let csv = jstr(&mut env, keys_csv);
    let out = ensure_logos_json(&path, &csv);
    to_jstr(&mut env, &out)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_omacharts_android_nativebridge_OmaCoreBridge_searchMarkets(
    mut env: JNIEnv,
    _class: JClass,
    query: JString,
) -> jstring {
    let q = jstr(&mut env, query);
    let out = search_markets_json(&q);
    to_jstr(&mut env, &out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mobile_fetch_window_converts_unix_seconds_to_end_time_ms() {
        assert_eq!(resolve_mobile_fetch_window(-2), (0, None));
        assert_eq!(resolve_mobile_fetch_window(0), (1500, None));
        assert_eq!(resolve_mobile_fetch_window(-1), (16, None));
        // Unix seconds (10 digits) -> exclusive end_time_ms (13 digits - 1ms)
        assert_eq!(
            resolve_mobile_fetch_window(1_795_916_940),
            (1500, Some(1_795_916_939_999))
        );
        // Already milliseconds (13 digits) -> exclusive -1ms
        assert_eq!(
            resolve_mobile_fetch_window(1_795_916_940_000),
            (1500, Some(1_795_916_939_999))
        );
    }

    #[test]
    fn cache_only_bundle_loads_local_candles_and_omits_heikin_ashi() {
        let tmp = std::env::temp_dir().join(format!(
            "omacharts_ffi_cache_only_{}.db",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&tmp);
        let db_str = tmp.to_string_lossy().to_string();
        {
            let mut db = OmaDb::open(&tmp).expect("open tmp db");
            let bars: Vec<Candle> = (0..60)
                .map(|i| {
                    let base = 0.050 + (i as f64) * 0.0002;
                    Candle {
                        time: 1_700_000_000 + i * 900,
                        open: base,
                        high: base + 0.0005,
                        low: base - 0.0004,
                        close: base + 0.0001,
                        volume: 1000.0 + i as f64 * 10.0,
                        quote_volume: 50.0,
                        taker_buy_volume: 500.0,
                        trades: 12,
                        global_volume: Some(2500.0),
                    }
                })
                .collect();
            db.cache_candles("strike:NIGHT-USD", "15m:mark", &bars)
                .expect("cache candles");
        }
        let raw = fetch_chart_bundle_json(&db_str, "strike:NIGHT-USD", "15m", "mark", -2);
        let parsed: serde_json::Value = serde_json::from_str(&raw).expect("valid json");
        assert_eq!(parsed["candles"].as_array().map(|a| a.len()), Some(60));
        assert_eq!(parsed["heikin_ashi"].as_array().map(|a| a.len()), Some(0));
        assert!(!parsed["vmc"]["bars"].as_array().unwrap().is_empty());
        let _ = std::fs::remove_file(&tmp);
    }
}
