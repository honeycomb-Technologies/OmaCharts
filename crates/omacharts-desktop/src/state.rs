use crate::theme::{OmaTheme, color_to_hex6, hex_to_hsv};
use omacharts_core::alerts::{
    AlertCrossingCondition, AlertEvalContext, AlertFrequency, AlertRuntimeMap, AlertSoundKind,
    AlertStatus, AlertTarget, AlertTriggerLog, DrawingAlertSubTarget, VmcOscMetric,
    VmcSignalAlertKind, VrvpAlertLevel, default_sub_target_for_drawing, drawing_kind_slug,
    evaluate_alerts_for_context, is_alertable_drawing, send_alert_webhook, synthesize_alert_wav,
};
use omacharts_core::db::{
    LayoutMode, OmaDb, PriceAlert, ThemeConfig, ThemePreset, TileState, WatchlistEntry,
    WorkspaceState, default_db_path,
};
use omacharts_core::drawings::{
    ChartPoint, Drawing, DrawingGeometry, DrawingHandle, DrawingTool, LineStyleKind, MagnetMode,
    default_fib_levels,
};
use omacharts_core::indicators::extras::{
    AdxResult, BollingerResult, CvdResult, IchimokuResult, KeltnerResult, MacdResult,
    RsiPaneResult, SqueezeResult, StochRsiResult, SupertrendResult, VwapResult, compute_adx,
    compute_atr_pane, compute_bollinger, compute_cvd, compute_ichimoku, compute_keltner,
    compute_macd, compute_psar, compute_rsi_pane, compute_sma_series, compute_squeeze,
    compute_stoch_rsi_pane, compute_supertrend, compute_vwap,
};
use omacharts_core::indicators::math::calc_ema;
use omacharts_core::indicators::vmc::{VmcResult, compute_vmc_cipher_b};
use omacharts_core::indicators::{EmaConfig, IndicatorConfig, PriceSource, SmaConfig};
use omacharts_core::providers::MarketEngine;
use omacharts_core::providers::strike::{StrikeWsEvent, spawn_strike_ws};
use omacharts_core::sync::{PairingPayload, get_or_create_sync_token, spawn_sync_server};
use omacharts_core::types::{
    AssetClass, Candle, CandleStyle, MarketInfo, ProviderId, StrikePriceType, TickerSnapshot,
    align_bar_open, badge_color_for_asset, f64_ord::TickSize, is_standard_timeframe,
    normalize_timeframe, parse_timeframe_seconds, resolve_base_interval,
    sort_timeframes_chronologically,
};
use rune::{TextEdit, Waker};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;

pub const DEFAULT_SYNC_PORT: u16 = 19471;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchlistTab {
    Core,
    Widget,
    Strike,
    TradFi,
    Dex,
}

impl WatchlistTab {
    pub fn label(self) -> &'static str {
        match self {
            WatchlistTab::Core => "Core",
            WatchlistTab::Widget => "Widget",
            WatchlistTab::Strike => "Strike",
            WatchlistTab::TradFi => "TradFi",
            WatchlistTab::Dex => "DEX",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndicatorTab {
    Favorites,
    Active,
    All,
    Overlays,
    Oscillators,
    VolumeProfile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolGroup {
    Lines,
    Shapes,
    Positions,
}

impl ToolGroup {
    pub fn tools(self) -> &'static [DrawingTool] {
        match self {
            ToolGroup::Lines => &[
                DrawingTool::Trendline,
                DrawingTool::Ray,
                DrawingTool::Extended,
                DrawingTool::HLine,
                DrawingTool::HRay,
                DrawingTool::VLine,
                DrawingTool::Channel,
            ],
            ToolGroup::Shapes => &[DrawingTool::Rect, DrawingTool::Brush],
            ToolGroup::Positions => &[
                DrawingTool::LongPos,
                DrawingTool::ShortPos,
                DrawingTool::Frvp,
            ],
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            ToolGroup::Lines => "Trend Line Tools",
            ToolGroup::Shapes => "Shapes & Brush",
            ToolGroup::Positions => "Positions & Range Profile",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawingPopover {
    None,
    ColorWheel,
    Width,
    Style,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertModalTab {
    Create,
    Active,
    Log,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertDraftTab {
    Price,
    Drawing,
    Indicator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertIndicatorKind {
    EmaPrice,
    EmaCross,
    Vrvp,
    VmcSignal,
    VmcOsc,
    VmcStochCross,
    RsiThreshold,
    SupertrendFlip,
}

impl AlertIndicatorKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::EmaPrice => "Price × EMA",
            Self::EmaCross => "EMA Cross",
            Self::Vrvp => "VRVP Level",
            Self::VmcSignal => "VMC Signal",
            Self::VmcOsc => "VMC Osc",
            Self::VmcStochCross => "Stoch K/D",
            Self::RsiThreshold => "RSI Level",
            Self::SupertrendFlip => "Supertrend",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AlertDraft {
    pub tab: AlertDraftTab,
    pub price_input: TextEdit,
    pub condition: AlertCrossingCondition,
    pub drawing_id: Option<String>,
    pub drawing_sub_target: DrawingAlertSubTarget,
    pub fib_ratio: f64,
    pub indicator_kind: AlertIndicatorKind,
    pub ema_period: usize,
    pub ema_fast: usize,
    pub ema_slow: usize,
    pub vrvp_level: VrvpAlertLevel,
    pub vmc_signal: VmcSignalAlertKind,
    pub vmc_metric: VmcOscMetric,
    pub osc_threshold_input: TextEdit,
    pub rsi_period: usize,
    pub supertrend_dir: Option<bool>,
    pub frequency: AlertFrequency,
    pub sound: AlertSoundKind,
    pub desktop_notify: bool,
    pub name_input: TextEdit,
    pub note_input: TextEdit,
    pub webhook_input: TextEdit,
}

impl Default for AlertDraft {
    fn default() -> Self {
        Self {
            tab: AlertDraftTab::Price,
            price_input: TextEdit::default(),
            condition: AlertCrossingCondition::Crossing,
            drawing_id: None,
            drawing_sub_target: DrawingAlertSubTarget::Line,
            fib_ratio: 0.618,
            indicator_kind: AlertIndicatorKind::EmaPrice,
            ema_period: 50,
            ema_fast: 20,
            ema_slow: 50,
            vrvp_level: VrvpAlertLevel::Poc,
            vmc_signal: VmcSignalAlertKind::BigBuy,
            vmc_metric: VmcOscMetric::Wt1,
            osc_threshold_input: TextEdit::new("0"),
            rsi_period: 14,
            supertrend_dir: None,
            frequency: AlertFrequency::OncePerBar,
            sound: AlertSoundKind::Chime,
            desktop_notify: true,
            name_input: TextEdit::default(),
            note_input: TextEdit::default(),
            webhook_input: TextEdit::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ActiveModal {
    None,
    TimeframeMenu,
    CandleStyleMenu,
    SymbolSearch,
    IndicatorSettings,
    AlertsModal,
    ThemeSettings,
    SyncModal,
    TextNote { tile_id: String, point: ChartPoint },
    EditTextNote { tile_id: String, drawing_id: String },
}

#[derive(Debug, Clone)]
pub enum ChartDragMode {
    Pan {
        tile_id: String,
        start_right_offset: f64,
        bar_spacing: f64,
        /// When `auto_scale == false`, dragging vertically also pans price 1:1 (TradingView `scrollTo`)
        start_price_range: Option<(f64, f64)>,
        internal_h: f32,
        log_scale: bool,
    },
    ScalePriceAxis {
        tile_id: String,
        start_y: f32,
        plot_h: f32,
        orig_min: f64,
        orig_max: f64,
        log_scale: bool,
    },
    ScaleTimeAxis {
        tile_id: String,
        start_x: f32,
        plot_w: f32,
        start_bar_spacing: f64,
    },
    ResizeVmcPane {
        tile_id: String,
        start_frac: f32,
        tile_h: f32,
    },
    ResizeWatchlist {
        start_width: f32,
    },
    MoveDrawing {
        tile_id: String,
        drawing_id: String,
        orig: Drawing,
        start_time: i64,
        start_price: f64,
    },
    EditDrawingHandle {
        tile_id: String,
        drawing_id: String,
        handle: DrawingHandle,
        orig: Drawing,
    },
    Brush {
        tile_id: String,
        drawing_id: String,
    },
}

pub enum BgEvent {
    CatalogLoaded(Vec<MarketInfo>),
    CandlesLoaded {
        tile_id: String,
        market_key: String,
        timeframe: String,
        price_type: StrikePriceType,
        candles: Result<Vec<Candle>, String>,
    },
    OlderCandlesLoaded {
        tile_id: String,
        market_key: String,
        timeframe: String,
        price_type: StrikePriceType,
        candles: Result<Vec<Candle>, String>,
    },
    RecentCandlesSynced {
        tile_id: String,
        market_key: String,
        timeframe: String,
        price_type: StrikePriceType,
        candles: Vec<Candle>,
    },
    TickersLoaded(Vec<TickerSnapshot>),
    SearchResults {
        seq: u64,
        results: Vec<MarketInfo>,
    },
    StrikeWs(StrikeWsEvent),
    SyncServerBound(u16),
    LogoReady {
        slug: String,
        path: PathBuf,
    },
}

fn cache_interval_key(market_key: &str, timeframe: &str, price_type: StrikePriceType) -> String {
    if market_key.starts_with("strike:") {
        format!("{timeframe}:{}", price_type.as_param())
    } else {
        timeframe.to_string()
    }
}

#[derive(Clone)]
pub struct TileRuntime {
    pub candles: Vec<Candle>,
    pub ema_series: Vec<(EmaConfig, Vec<Option<f64>>)>,
    pub sma_series: Vec<(SmaConfig, Vec<Option<f64>>)>,
    pub bollinger: BollingerResult,
    pub vwap: VwapResult,
    pub supertrend: SupertrendResult,
    pub ichimoku: IchimokuResult,
    pub psar: Vec<Option<(f64, bool)>>,
    pub keltner: KeltnerResult,
    pub vmc: VmcResult,
    pub rsi_pane: RsiPaneResult,
    pub macd: MacdResult,
    pub stoch_rsi_pane: StochRsiResult,
    pub squeeze: SqueezeResult,
    pub atr_pane: Vec<Option<f64>>,
    pub adx: AdxResult,
    pub cvd: CvdResult,
    pub drawings: Vec<Drawing>,
    pub undo_stack: Vec<Vec<Drawing>>,
    pub redo_stack: Vec<Vec<Drawing>>,
    /// TradingView `timeScale.barSpacing`: horizontal pixels per bar (preserved across window resizes!)
    pub bar_spacing: f64,
    /// TradingView `timeScale.rightOffset`: empty bars past the latest candle index (anchored to right edge!)
    pub right_offset: f64,
    /// TradingView `priceScale.autoScale`: true = auto-frame visible candles into scaleMargins
    pub auto_scale: bool,
    /// Active manual price range `(p_min, p_max)` when `auto_scale == false` (dragged via right axis)
    pub manual_price_range: Option<(f64, f64)>,
    /// Fraction of tile height dedicated to the oscillator sub-panes (0.14..=0.65, draggable splitter!)
    pub vmc_frac: f32,
    /// Last laid-out plot bounds `[w, h]` for tile, main, and vmc panes
    pub tile_size: [f32; 2],
    pub main_size: [f32; 2],
    pub vmc_size: [f32; 2],
    pub hover_main: Option<[f32; 2]>,
    pub hover_vmc: Option<[f32; 2]>,
    pub loading: bool,
    pub loading_older: bool,
    pub history_exhausted: bool,
    pub older_retry_after: f64,
    pub error: Option<String>,
}

impl Default for TileRuntime {
    fn default() -> Self {
        Self {
            candles: Vec::new(),
            ema_series: Vec::new(),
            sma_series: Vec::new(),
            bollinger: BollingerResult::default(),
            vwap: VwapResult::default(),
            supertrend: SupertrendResult::default(),
            ichimoku: IchimokuResult::default(),
            psar: Vec::new(),
            keltner: KeltnerResult::default(),
            vmc: VmcResult::default(),
            rsi_pane: RsiPaneResult::default(),
            macd: MacdResult::default(),
            stoch_rsi_pane: StochRsiResult::default(),
            squeeze: SqueezeResult::default(),
            atr_pane: Vec::new(),
            adx: AdxResult::default(),
            cvd: CvdResult::default(),
            drawings: Vec::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            bar_spacing: 8.5,
            right_offset: 8.0,
            auto_scale: true,
            manual_price_range: None,
            vmc_frac: 0.28,
            tile_size: [1136.0, 854.0],
            main_size: [1136.0, 616.0],
            vmc_size: [1136.0, 238.0],
            hover_main: None,
            hover_vmc: None,
            loading: false,
            loading_older: false,
            history_exhausted: false,
            older_retry_after: 0.0,
            error: None,
        }
    }
}

pub struct AppState {
    pub theme: OmaTheme,
    pub db: OmaDb,
    pub db_path: PathBuf,
    pub rt: Arc<tokio::runtime::Runtime>,
    pub engine: MarketEngine,
    pub waker: Option<Waker>,
    pub ev_tx: mpsc::UnboundedSender<BgEvent>,
    pub ev_rx: mpsc::UnboundedReceiver<BgEvent>,
    pub ws_handle: Option<tokio::task::JoinHandle<()>>,
    pub ws_connected: bool,
    pub ws_symbol: String,
    pub ws_interval: String,

    pub sync_port: u16,
    pub sync_token: String,
    pub lan_ip: String,
    pub device_name: String,

    pub workspace: WorkspaceState,
    pub catalog: Vec<MarketInfo>,
    pub tickers: HashMap<String, TickerSnapshot>,
    pub core_watchlist: Vec<String>,
    pub widget_watchlist: Vec<String>,
    pub watchlist_tab: WatchlistTab,
    pub watchlist_width: f32,

    pub runtimes: HashMap<String, TileRuntime>,
    pub active_tool: DrawingTool,
    pub group_line_tool: DrawingTool,
    pub group_shape_tool: DrawingTool,
    pub group_pos_tool: DrawingTool,
    pub open_tool_flyout: Option<(ToolGroup, f32)>,
    pub hovered_rail_tip: Option<(String, Option<String>, f32)>,
    pub stay_in_drawing_mode: bool,
    pub lock_all_drawings: bool,
    pub hide_all_drawings: bool,
    pub magnet: MagnetMode,
    pub selected_drawing_id: Option<String>,
    pub drawing_popover: DrawingPopover,
    pub color_hsv: [f32; 3],
    pub color_drag_undo_pushed: bool,
    pub draft_tile_id: Option<String>,
    pub draft_points: Vec<ChartPoint>,
    pub drag_mode: Option<ChartDragMode>,

    pub alerts: Vec<PriceAlert>,
    pub alert_logs: Vec<AlertTriggerLog>,
    pub alert_runtime: AlertRuntimeMap,
    pub unread_alert_count: usize,
    pub alert_modal_tab: AlertModalTab,
    pub alert_draft: AlertDraft,
    pub last_alert_eval: f64,

    pub modal: ActiveModal,
    pub indicator_tab: IndicatorTab,
    pub indicator_search_input: TextEdit,
    pub indicator_settings_id: Option<String>,
    pub vrvp_rows_input: TextEdit,
    pub search_input: TextEdit,
    pub search_results: Vec<MarketInfo>,
    pub search_seq: u64,
    pub custom_tf_input: TextEdit,
    pub tf_add_open: bool,
    pub tf_sec_minutes_open: bool,
    pub tf_sec_hours_open: bool,
    pub tf_sec_days_open: bool,
    pub text_note_input: TextEdit,
    pub ema_period_input: TextEdit,
    pub sma_period_input: TextEdit,
    pub theme_bg_input: TextEdit,
    pub theme_accent_input: TextEdit,
    pub theme_bull_input: TextEdit,
    pub theme_bear_input: TextEdit,

    pub status_toast: Option<(String, f64)>,
    pub clock_now: f64,
    pub last_sec_tick: i64,
    pub last_theme_poll: f64,
    pub last_ticker_poll: f64,
    pub demo_mode: bool,
    pub image_cache: Option<rune::ImageCache>,
    pub loaded_logos: HashMap<String, rune::Image>,
    pub logo_cache_dir: PathBuf,
    pub logo_requested: std::collections::HashSet<String>,
}

impl AppState {
    pub fn new() -> Self {
        let db_path = default_db_path();
        let db = OmaDb::open(&db_path)
            .or_else(|_| OmaDb::open_in_memory())
            .expect("SQLite opens");
        let mut workspace = db.load_workspace().unwrap_or_default();
        sort_timeframes_chronologically(&mut workspace.pinned_timeframes);
        sort_timeframes_chronologically(&mut workspace.custom_timeframes);
        workspace.custom_timeframes.retain(|tf| !is_standard_timeframe(tf));
        let sync_token = get_or_create_sync_token(&db)
            .unwrap_or_else(|_| omacharts_core::sync::generate_pairing_token());
        let core_watchlist = db
            .load_watchlist("core")
            .unwrap_or_default()
            .into_iter()
            .map(|e| e.market_key)
            .collect();
        let widget_watchlist = db
            .load_watchlist("widget")
            .unwrap_or_default()
            .into_iter()
            .map(|e| e.market_key)
            .collect();
        let alerts = db.load_active_alerts().unwrap_or_default();
        let alert_logs = db.load_alert_logs(120).unwrap_or_default();

        let rt = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(3)
                .enable_all()
                .build()
                .expect("Tokio runtime builds"),
        );
        let (ev_tx, ev_rx) = mpsc::unbounded_channel();

        let mut runtimes = HashMap::new();
        for tile in &workspace.tiles {
            let mut tr = TileRuntime::default();
            tr.drawings = db.load_drawings(&tile.market_key).unwrap_or_default();
            runtimes.insert(tile.id.clone(), tr);
        }

        let device_name = std::env::var("HOSTNAME")
            .or_else(|_| std::fs::read_to_string("/etc/hostname"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Omarchy Desktop".to_string());

        let theme = OmaTheme::from_config(&workspace.theme);
        let theme_bg_input = TextEdit::new(color_to_hex6(theme.bg));
        let theme_accent_input = TextEdit::new(theme.accent_hex.clone());
        let theme_bull_input = TextEdit::new(color_to_hex6(theme.bull));
        let theme_bear_input = TextEdit::new(color_to_hex6(theme.bear));
        let vrvp_rows_input = TextEdit::new(workspace.indicators.vrvp.row_count.to_string());

        Self {
            theme,
            db,
            db_path,
            rt,
            engine: MarketEngine::new(),
            waker: None,
            ev_tx,
            ev_rx,
            ws_handle: None,
            ws_connected: false,
            ws_symbol: String::new(),
            ws_interval: String::new(),
            sync_port: DEFAULT_SYNC_PORT,
            sync_token,
            lan_ip: detect_lan_ip(),
            device_name,
            workspace,
            catalog: Vec::new(),
            tickers: HashMap::new(),
            core_watchlist,
            widget_watchlist,
            watchlist_tab: WatchlistTab::Core,
            watchlist_width: 252.0,
            runtimes,
            active_tool: DrawingTool::Cursor,
            group_line_tool: DrawingTool::Trendline,
            group_shape_tool: DrawingTool::Rect,
            group_pos_tool: DrawingTool::LongPos,
            open_tool_flyout: None,
            hovered_rail_tip: None,
            stay_in_drawing_mode: false,
            lock_all_drawings: false,
            hide_all_drawings: false,
            magnet: MagnetMode::Weak,
            selected_drawing_id: None,
            drawing_popover: DrawingPopover::None,
            color_hsv: [270.0, 0.48, 0.98],
            color_drag_undo_pushed: false,
            draft_tile_id: None,
            draft_points: Vec::new(),
            drag_mode: None,
            alerts,
            alert_logs,
            alert_runtime: AlertRuntimeMap::new(),
            unread_alert_count: 0,
            alert_modal_tab: AlertModalTab::Create,
            alert_draft: AlertDraft::default(),
            last_alert_eval: 0.0,
            modal: ActiveModal::None,
            indicator_tab: IndicatorTab::All,
            indicator_search_input: TextEdit::default(),
            indicator_settings_id: None,
            vrvp_rows_input,
            search_input: TextEdit::default(),
            search_results: Vec::new(),
            search_seq: 0,
            custom_tf_input: TextEdit::default(),
            tf_add_open: false,
            tf_sec_minutes_open: true,
            tf_sec_hours_open: true,
            tf_sec_days_open: true,
            text_note_input: TextEdit::default(),
            ema_period_input: TextEdit::new("21"),
            sma_period_input: TextEdit::new("20"),
            theme_bg_input,
            theme_accent_input,
            theme_bull_input,
            theme_bear_input,
            status_toast: None,
            clock_now: 0.0,
            last_sec_tick: chrono::Utc::now().timestamp(),
            last_theme_poll: 0.0,
            last_ticker_poll: -100.0,
            demo_mode: false,
            image_cache: None,
            loaded_logos: HashMap::new(),
            logo_cache_dir: omacharts_core::logos::default_logo_cache_dir(),
            logo_requested: std::collections::HashSet::new(),
        }
    }

    pub fn logo_image_for(&self, symbol_or_base: &str) -> Option<&rune::Image> {
        let slug = omacharts_core::logos::logo_slug(symbol_or_base);
        self.loaded_logos.get(&slug)
    }

    pub fn prefetch_logos_for_markets(&mut self, markets: &[MarketInfo]) {
        if self.demo_mode || rune::is_headless() {
            return;
        }
        let Some(waker) = self.waker.clone() else {
            return;
        };
        for m in markets {
            let slug = omacharts_core::logos::logo_slug(&m.base_asset);
            if self.loaded_logos.contains_key(&slug) {
                continue;
            }
            if let Some(existing) = omacharts_core::logos::cached_logo_path(&self.logo_cache_dir, &slug) {
                if let Some(cache) = &self.image_cache {
                    self.loaded_logos.insert(slug, cache.file(existing, 32.0, 2.0));
                }
                continue;
            }
            if !self.logo_requested.insert(slug.clone()) {
                continue;
            }
            let client = self.engine.client().clone();
            let dir = self.logo_cache_dir.clone();
            let info = m.clone();
            let tx = self.ev_tx.clone();
            let w = waker.clone();
            self.rt.spawn(async move {
                if let Some(path) = omacharts_core::logos::ensure_official_logo(&client, &dir, &info).await {
                    let _ = tx.send(BgEvent::LogoReady { slug, path });
                    w();
                }
            });
        }
    }

    pub fn prefetch_watchlist_logos(&mut self) {
        let mut keys: Vec<String> = self.core_watchlist.clone();
        keys.extend(self.widget_watchlist.iter().cloned());
        for t in &self.workspace.tiles {
            keys.push(t.market_key.clone());
        }
        let infos: Vec<MarketInfo> = keys.iter().map(|k| self.market_for_key(k)).collect();
        self.prefetch_logos_for_markets(&infos);
    }

    pub fn setup_live(&mut self, waker: Waker) {
        self.waker = Some(waker.clone());
        self.image_cache = Some(rune::ImageCache::new(waker.clone()));
        if self.demo_mode || rune::is_headless() {
            return;
        }
        self.prefetch_watchlist_logos();

        // 1. Start LAN / Tailscale SQLite delta sync listener for Android Companion App
        let db_path = self.db_path.clone();
        let token = self.sync_token.clone();
        let tx = self.ev_tx.clone();
        let w = waker.clone();
        self.rt.spawn(async move {
            let preferred: SocketAddr = ([0, 0, 0, 0], DEFAULT_SYNC_PORT).into();
            let bound = match spawn_sync_server(db_path.clone(), token.clone(), preferred).await {
                Ok(addr) => Ok(addr),
                Err(_) => {
                    let fallback: SocketAddr = ([0, 0, 0, 0], 0).into();
                    spawn_sync_server(db_path, token, fallback).await
                }
            };
            if let Ok(addr) = bound {
                let _ = tx.send(BgEvent::SyncServerBound(addr.port()));
                w();
            }
        });

        // 2. Load multi-provider market catalog
        let engine = self.engine.clone();
        let tx = self.ev_tx.clone();
        let w = waker.clone();
        self.rt.spawn(async move {
            let catalog = engine.load_catalog().await;
            let _ = tx.send(BgEvent::CatalogLoaded(catalog));
            w();
        });

        // 3. Load candles for visible tiles & start Strike WS
        let visible_ids: Vec<String> = self
            .visible_tiles()
            .into_iter()
            .map(|t| t.id.clone())
            .collect();
        for id in visible_ids {
            self.request_tile_candles(&id);
        }
        self.restart_active_ws();
        self.request_watchlist_tickers();

        // 4. Lightweight 1-second candle countdown ticker
        let w_tick = waker;
        self.rt.spawn(async move {
            let mut iv = tokio::time::interval(std::time::Duration::from_secs(1));
            iv.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                iv.tick().await;
                w_tick();
            }
        });
    }

    pub fn active_tile(&self) -> &TileState {
        self.workspace
            .tiles
            .iter()
            .find(|t| t.id == self.workspace.active_tile_id)
            .unwrap_or(&self.workspace.tiles[0])
    }

    pub fn active_tile_mut(&mut self) -> &mut TileState {
        let id = self.workspace.active_tile_id.clone();
        if let Some(pos) = self.workspace.tiles.iter().position(|t| t.id == id) {
            &mut self.workspace.tiles[pos]
        } else {
            &mut self.workspace.tiles[0]
        }
    }

    pub fn visible_tiles(&self) -> Vec<&TileState> {
        let n = match self.workspace.layout {
            LayoutMode::Single => 1,
            LayoutMode::SplitH | LayoutMode::SplitV => 2,
            LayoutMode::Quad => 4,
        };
        self.workspace.tiles.iter().take(n).collect()
    }

    pub fn market_for_key(&self, key: &str) -> MarketInfo {
        MarketEngine::resolve_market_key(key, &self.catalog)
    }

    pub fn pairing_payload(&self) -> PairingPayload {
        PairingPayload {
            app: "omacharts".into(),
            host: self.lan_ip.clone(),
            port: self.sync_port,
            token: self.sync_token.clone(),
            device_name: self.device_name.clone(),
        }
    }

    pub fn save_workspace(&mut self) {
        self.workspace.updated_at = chrono::Utc::now().timestamp();
        let _ = self.db.save_workspace(&self.workspace);
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        self.status_toast = Some((msg.into(), self.clock_now + 3.2));
    }

    pub fn request_tile_candles(&mut self, tile_id: &str) {
        let Some(tile) = self.workspace.tiles.iter().find(|t| t.id == tile_id).cloned() else {
            return;
        };
        let market = self.market_for_key(&tile.market_key);
        let rt_entry = self.runtimes.entry(tile.id.clone()).or_default();
        rt_entry.loading = true;
        rt_entry.loading_older = false;
        rt_entry.history_exhausted = false;
        rt_entry.older_retry_after = 0.0;
        rt_entry.error = None;
        rt_entry.drawings = self.db.load_drawings(&tile.market_key).unwrap_or_default();

        // Hydrate immediately from local SQLite cache (isolated by priceType on Strike!)
        let cache_iv = cache_interval_key(&tile.market_key, &tile.timeframe, tile.strike_price_type);
        if rt_entry.candles.is_empty()
            && let Ok(cached) = self.db.load_cached_candles(&tile.market_key, &cache_iv, 50_000)
            && !cached.is_empty()
        {
            rt_entry.candles = cached;
            recompute_tile_indicators(rt_entry, &self.workspace.indicators);
            fit_tile_viewport(rt_entry);
        }

        if self.demo_mode || rune::is_headless() {
            rt_entry.loading = false;
            return;
        }

        let engine = self.engine.clone();
        let tx = self.ev_tx.clone();
        let waker = self.waker.clone();
        let tid = tile.id.clone();
        let mkey = tile.market_key.clone();
        let tf = tile.timeframe.clone();
        let ptype = tile.strike_price_type;
        self.rt.spawn(async move {
            // Fetch 1,500 bars initially (3x deeper out of the gate; auto-backfills deeper as you pan left!)
            let res = engine.fetch_candles(&market, &tf, ptype, 1500, None).await;
            let _ = tx.send(BgEvent::CandlesLoaded {
                tile_id: tid,
                market_key: mkey,
                timeframe: tf,
                price_type: ptype,
                candles: res,
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    /// Lightweight background reconciliation of the last few bars on candle close
    /// so server OHLCV stays 100% identical to Strike/exchange candles without resetting viewport.
    pub fn request_recent_candles_reconcile(&mut self, tile_id: &str) {
        if self.demo_mode || rune::is_headless() {
            return;
        }
        let Some(tile) = self.workspace.tiles.iter().find(|t| t.id == tile_id).cloned() else {
            return;
        };
        let market = self.market_for_key(&tile.market_key);
        let engine = self.engine.clone();
        let tx = self.ev_tx.clone();
        let waker = self.waker.clone();
        let tid = tile.id.clone();
        let mkey = tile.market_key.clone();
        let tf = tile.timeframe.clone();
        let ptype = tile.strike_price_type;
        self.rt.spawn(async move {
            if let Ok(bars) = engine.fetch_candles(&market, &tf, ptype, 12, None).await
                && !bars.is_empty()
            {
                let _ = tx.send(BgEvent::RecentCandlesSynced {
                    tile_id: tid,
                    market_key: mkey,
                    timeframe: tf,
                    price_type: ptype,
                    candles: bars,
                });
                if let Some(w) = waker {
                    w();
                }
            }
        });
    }

    /// Automatically fetches the next 1,500 older historical candles when the user pans/zooms
    /// near the left edge of loaded data (TradingView infinite historical scroll-back).
    pub fn maybe_backfill_history(&mut self, tile_id: &str) {
        if self.demo_mode || rune::is_headless() {
            return;
        }
        let now = self.clock_now;
        let should_fetch = self.runtimes.get(tile_id).is_some_and(|rt| {
            if rt.loading
                || rt.loading_older
                || rt.history_exhausted
                || rt.candles.is_empty()
                || now < rt.older_retry_after
            {
                return false;
            }
            if rt.candles.len() >= 100_000 {
                return false;
            }
            let plot_w = (rt.main_size[0] - 86.0).max(100.0) as f64;
            let vis_count = (plot_w / rt.bar_spacing.max(0.25)).max(2.0);
            let base_index = rt.candles.len().saturating_sub(1) as f64;
            let vis_start = base_index + rt.right_offset - vis_count + 0.5;
            let threshold = (vis_count * 0.65).max(120.0);
            vis_start < threshold
        });
        if should_fetch {
            self.request_older_candles(tile_id);
        }
    }

    pub fn request_older_candles(&mut self, tile_id: &str) {
        if self.demo_mode || rune::is_headless() {
            return;
        }
        let Some(tile) = self.workspace.tiles.iter().find(|t| t.id == tile_id).cloned() else {
            return;
        };
        let now = self.clock_now;
        let oldest_sec = match self.runtimes.get_mut(tile_id) {
            Some(rt)
                if !rt.loading
                    && !rt.loading_older
                    && !rt.history_exhausted
                    && now >= rt.older_retry_after
                    && !rt.candles.is_empty()
                    && rt.candles.len() < 100_000 =>
            {
                rt.loading_older = true;
                rt.candles[0].time
            }
            _ => return,
        };
        let market = self.market_for_key(&tile.market_key);
        let engine = self.engine.clone();
        let tx = self.ev_tx.clone();
        let waker = self.waker.clone();
        let tid = tile.id.clone();
        let mkey = tile.market_key.clone();
        let tf = tile.timeframe.clone();
        let ptype = tile.strike_price_type;
        let end_time_ms = oldest_sec * 1000 - 1;

        self.rt.spawn(async move {
            let res = engine
                .fetch_candles(&market, &tf, ptype, 1500, Some(end_time_ms))
                .await;
            let _ = tx.send(BgEvent::OlderCandlesLoaded {
                tile_id: tid,
                market_key: mkey,
                timeframe: tf,
                price_type: ptype,
                candles: res,
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn request_watchlist_tickers(&mut self) {
        if self.demo_mode || rune::is_headless() {
            return;
        }
        let mut keys = Vec::new();
        for k in &self.core_watchlist {
            if !keys.contains(k) {
                keys.push(k.clone());
            }
        }
        for k in &self.widget_watchlist {
            if !keys.contains(k) {
                keys.push(k.clone());
            }
        }
        for t in &self.workspace.tiles {
            if !keys.contains(&t.market_key) {
                keys.push(t.market_key.clone());
            }
        }
        for m in self.catalog.iter().filter(|m| m.provider == ProviderId::Strike).take(24) {
            let k = m.key();
            if !keys.contains(&k) {
                keys.push(k);
            }
        }

        let engine = self.engine.clone();
        let catalog = self.catalog.clone();
        let tx = self.ev_tx.clone();
        let waker = self.waker.clone();
        self.rt.spawn(async move {
            let snaps = engine.fetch_widget_tickers(&keys, &catalog).await;
            let _ = tx.send(BgEvent::TickersLoaded(snaps));
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn restart_active_ws(&mut self) {
        if self.demo_mode || rune::is_headless() {
            return;
        }
        let tile = self.active_tile().clone();
        let market = self.market_for_key(&tile.market_key);
        let (base_tf, _) = resolve_base_interval(&tile.timeframe);
        let target_sym = if market.provider == ProviderId::Strike {
            market.symbol.clone()
        } else {
            "BTC-USD".to_string()
        };
        if self.ws_symbol == target_sym && self.ws_interval == base_tf && self.ws_handle.is_some() {
            return;
        }
        if let Some(h) = self.ws_handle.take() {
            h.abort();
        }
        self.ws_symbol = target_sym.clone();
        self.ws_interval = base_tf.to_string();

        let (ws_tx, mut ws_rx) = mpsc::unbounded_channel();
        let ev_tx = self.ev_tx.clone();
        let waker = self.waker.clone();

        let _guard = self.rt.enter();
        let ws_task = spawn_strike_ws(target_sym, base_tf.to_string(), ws_tx);
        self.rt.spawn(async move {
            while let Some(ev) = ws_rx.recv().await {
                if ev_tx.send(BgEvent::StrikeWs(ev)).is_err() {
                    break;
                }
                if let Some(w) = &waker {
                    w();
                }
            }
        });
        self.ws_handle = Some(ws_task);
    }

    pub fn set_active_market(&mut self, market_key: String) {
        let tid = self.workspace.active_tile_id.clone();
        if let Some(tile) = self.workspace.tiles.iter_mut().find(|t| t.id == tid) {
            if tile.market_key == market_key {
                return;
            }
            tile.market_key = market_key.clone();
        }
        if let Some(rt) = self.runtimes.get_mut(&tid) {
            rt.candles.clear();
            rt.drawings = self.db.load_drawings(&market_key).unwrap_or_default();
        }
        self.selected_drawing_id = None;
        self.drawing_popover = DrawingPopover::None;
        self.draft_points.clear();
        self.draft_tile_id = None;
        self.save_workspace();
        self.request_tile_candles(&tid);
        self.restart_active_ws();
    }

    pub fn set_active_timeframe(&mut self, tf: String) {
        let tid = self.workspace.active_tile_id.clone();
        if let Some(tile) = self.workspace.tiles.iter_mut().find(|t| t.id == tid) {
            if tile.timeframe == tf {
                return;
            }
            tile.timeframe = tf;
        }
        if let Some(rt) = self.runtimes.get_mut(&tid) {
            rt.candles.clear();
        }
        self.save_workspace();
        self.request_tile_candles(&tid);
        self.restart_active_ws();
    }

    pub fn set_strike_price_type(&mut self, pt: StrikePriceType) {
        let tid = self.workspace.active_tile_id.clone();
        if let Some(tile) = self.workspace.tiles.iter_mut().find(|t| t.id == tid) {
            if tile.strike_price_type == pt {
                return;
            }
            tile.strike_price_type = pt;
        }
        if let Some(rt) = self.runtimes.get_mut(&tid) {
            rt.candles.clear();
        }
        self.save_workspace();
        self.request_tile_candles(&tid);
    }

    pub fn set_layout(&mut self, layout: LayoutMode) {
        self.workspace.layout = layout;
        self.save_workspace();
        let need: Vec<String> = self
            .visible_tiles()
            .into_iter()
            .filter(|t| {
                self.runtimes
                    .get(&t.id)
                    .map(|r| r.candles.is_empty())
                    .unwrap_or(true)
            })
            .map(|t| t.id.clone())
            .collect();
        for id in need {
            self.request_tile_candles(&id);
        }
    }

    pub fn toggle_pin_timeframe(&mut self, tf: &str) {
        let Some(canonical) = normalize_timeframe(tf) else {
            return;
        };
        if let Some(pos) = self
            .workspace
            .pinned_timeframes
            .iter()
            .position(|t| t == &canonical)
        {
            self.workspace.pinned_timeframes.remove(pos);
        } else {
            self.workspace.pinned_timeframes.push(canonical);
            sort_timeframes_chronologically(&mut self.workspace.pinned_timeframes);
        }
        self.save_workspace();
    }

    pub fn add_custom_timeframe(&mut self, raw: &str) {
        let Some(tf) = normalize_timeframe(raw) else {
            self.toast("Invalid timeframe (use e.g. 2m, 7m, 45m, 3h, 2d, 1M)");
            return;
        };
        if !is_standard_timeframe(&tf) && !self.workspace.custom_timeframes.contains(&tf) {
            self.workspace.custom_timeframes.push(tf.clone());
            sort_timeframes_chronologically(&mut self.workspace.custom_timeframes);
        }
        if !self.workspace.pinned_timeframes.contains(&tf) {
            self.workspace.pinned_timeframes.push(tf.clone());
            sort_timeframes_chronologically(&mut self.workspace.pinned_timeframes);
        }
        self.custom_tf_input = TextEdit::default();
        self.tf_add_open = false;
        self.modal = ActiveModal::None;
        self.set_active_timeframe(tf.clone());
        self.toast(format!("Added & starred {tf}"));
    }

    pub fn remove_custom_timeframe(&mut self, tf: &str) {
        self.workspace.custom_timeframes.retain(|t| t != tf);
        self.workspace.pinned_timeframes.retain(|t| t != tf);
        let active_is_removed = self
            .workspace
            .tiles
            .iter()
            .find(|t| t.id == self.workspace.active_tile_id)
            .map(|t| t.timeframe == tf)
            .unwrap_or(false);
        if active_is_removed {
            let fallback = self
                .workspace
                .pinned_timeframes
                .first()
                .cloned()
                .unwrap_or_else(|| "15m".to_string());
            self.set_active_timeframe(fallback);
        } else {
            self.save_workspace();
        }
        self.toast(format!("Removed {tf}"));
    }

    pub fn toggle_widget_token(&mut self, market_key: &str) {
        let now = chrono::Utc::now().timestamp();
        if let Some(pos) = self.widget_watchlist.iter().position(|k| k == market_key) {
            self.widget_watchlist.remove(pos);
            let _ = self.db.upsert_watchlist_entry(&WatchlistEntry {
                list_name: "widget".into(),
                market_key: market_key.to_string(),
                position: pos as i32,
                updated_at: now,
                deleted: true,
            });
            self.toast("Removed from Android Widget list");
        } else {
            let pos = self.widget_watchlist.len() as i32;
            self.widget_watchlist.push(market_key.to_string());
            let _ = self.db.upsert_watchlist_entry(&WatchlistEntry {
                list_name: "widget".into(),
                market_key: market_key.to_string(),
                position: pos,
                updated_at: now,
                deleted: false,
            });
            self.toast("Pinned to Android Widget list");
        }
    }

    pub fn recompute_all_indicators(&mut self) {
        let cfg = self.workspace.indicators.clone();
        for rt in self.runtimes.values_mut() {
            recompute_tile_indicators(rt, &cfg);
        }
        self.save_workspace();
    }

    pub fn toggle_favorite_indicator(&mut self, id: &str) {
        let favs = &mut self.workspace.indicators.favorite_indicators;
        if let Some(pos) = favs.iter().position(|x| x == id) {
            favs.remove(pos);
        } else {
            favs.push(id.to_string());
        }
        self.save_workspace();
    }

    pub fn set_vrvp_rows(&mut self, rows: usize) {
        let clamped = rows.clamp(8, 500);
        self.workspace.indicators.vrvp.row_count = clamped;
        self.vrvp_rows_input = TextEdit::new(clamped.to_string());
        self.save_workspace();
    }

    pub fn apply_vrvp_rows_input(&mut self) {
        if let Ok(n) = self.vrvp_rows_input.text.trim().parse::<usize>() {
            self.set_vrvp_rows(n);
        } else {
            self.vrvp_rows_input =
                TextEdit::new(self.workspace.indicators.vrvp.row_count.to_string());
        }
    }

    pub fn open_indicators_modal(&mut self, inspect: Option<&str>) {
        self.modal = ActiveModal::IndicatorSettings;
        self.indicator_settings_id = inspect.map(str::to_string);
        self.vrvp_rows_input = TextEdit::new(self.workspace.indicators.vrvp.row_count.to_string());
        if inspect.is_none() {
            self.indicator_search_input = TextEdit::default();
        }
    }

    pub fn trigger_search(&mut self) {
        let q = self.search_input.text.trim().to_string();
        self.search_seq = self.search_seq.wrapping_add(1);
        let seq = self.search_seq;

        // Instant local filter
        let ql = q.to_ascii_lowercase();
        self.search_results = self
            .catalog
            .iter()
            .filter(|m| {
                ql.is_empty()
                    || m.symbol.to_ascii_lowercase().contains(&ql)
                    || m.base_asset.to_ascii_lowercase().contains(&ql)
                    || m.display_name.to_ascii_lowercase().contains(&ql)
                    || m.provider.as_str().contains(&ql)
            })
            .take(50)
            .cloned()
            .collect();

        if ql.len() < 2 || self.demo_mode || rune::is_headless() {
            return;
        }

        let engine = self.engine.clone();
        let catalog = self.catalog.clone();
        let tx = self.ev_tx.clone();
        let waker = self.waker.clone();
        self.rt.spawn(async move {
            let results = engine.search_everywhere(&q, &catalog).await;
            let _ = tx.send(BgEvent::SearchResults { seq, results });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn select_tool(&mut self, tool: DrawingTool) {
        self.active_tool = tool;
        self.draft_points.clear();
        self.draft_tile_id = None;
        self.open_tool_flyout = None;
        if ToolGroup::Lines.tools().contains(&tool) {
            self.group_line_tool = tool;
        } else if ToolGroup::Shapes.tools().contains(&tool) {
            self.group_shape_tool = tool;
        } else if ToolGroup::Positions.tools().contains(&tool) {
            self.group_pos_tool = tool;
        }
    }

    pub fn finish_drawing_placement(&mut self) {
        if !self.stay_in_drawing_mode {
            self.active_tool = DrawingTool::Cursor;
        }
    }

    pub fn selected_drawing(&self) -> Option<&Drawing> {
        let sel = self.selected_drawing_id.as_deref()?;
        let rt = self.runtimes.get(&self.workspace.active_tile_id)?;
        rt.drawings.iter().find(|d| d.id == sel && !d.deleted)
    }

    pub fn mutate_selected_drawing(&mut self, f: impl FnOnce(&mut Drawing)) {
        let Some(sel) = self.selected_drawing_id.clone() else {
            return;
        };
        let tid = self.workspace.active_tile_id.clone();
        let updated = if let Some(rt) = self.runtimes.get_mut(&tid) {
            if let Some(pos) = rt.drawings.iter().position(|d| d.id == sel) {
                rt.undo_stack.push(rt.drawings.clone());
                rt.redo_stack.clear();
                f(&mut rt.drawings[pos]);
                rt.drawings[pos].updated_at = chrono::Utc::now().timestamp();
                Some(rt.drawings[pos].clone())
            } else {
                None
            }
        } else {
            None
        };
        if let Some(drw) = updated {
            let _ = self.db.upsert_drawing(&drw);
        }
    }

    pub fn clone_selected_drawing(&mut self) {
        let Some(orig) = self.selected_drawing().cloned() else {
            return;
        };
        let tid = self.workspace.active_tile_id.clone();
        let step = parse_timeframe_seconds(&self.active_tile().timeframe).unwrap_or(900);
        let dp = self
            .runtimes
            .get(&tid)
            .and_then(|r| r.candles.last())
            .map(|c| c.close * 0.008)
            .unwrap_or(0.0);
        let now = chrono::Utc::now().timestamp();
        let mut copy = orig;
        copy.id = format!(
            "drw-clone-{}-{}",
            now,
            chrono::Utc::now().timestamp_subsec_nanos() & 0xFFFF
        );
        copy.locked = false;
        copy.updated_at = now;
        copy.translate(step * 4, dp);
        self.push_drawing(&tid, copy);
        self.toast("Cloned drawing");
    }

    pub fn push_drawing(&mut self, tile_id: &str, drawing: Drawing) {
        if let Some(rt) = self.runtimes.get_mut(tile_id) {
            rt.undo_stack.push(rt.drawings.clone());
            rt.redo_stack.clear();
            rt.drawings.push(drawing.clone());
        }
        let _ = self.db.upsert_drawing(&drawing);
        self.selected_drawing_id = Some(drawing.id);
    }

    pub fn delete_selected_drawing(&mut self) {
        let Some(sel) = self.selected_drawing_id.take() else {
            return;
        };
        self.drawing_popover = DrawingPopover::None;
        let tid = self.workspace.active_tile_id.clone();
        if let Some(rt) = self.runtimes.get_mut(&tid) {
            if rt.drawings.iter().any(|d| d.id == sel) {
                rt.undo_stack.push(rt.drawings.clone());
                rt.redo_stack.clear();
                rt.drawings.retain(|d| d.id != sel);
            }
        }
        let _ = self.db.soft_delete_drawing(&sel);
    }

    pub fn sync_color_wheel_from_selected(&mut self) {
        if let Some(drw) = self.selected_drawing() {
            self.color_hsv = hex_to_hsv(&drw.color);
        }
    }

    pub fn set_selected_drawing_color_live(&mut self, hex: String, push_undo: bool) {
        let Some(sel) = self.selected_drawing_id.clone() else {
            return;
        };
        let tid = self.workspace.active_tile_id.clone();
        if let Some(rt) = self.runtimes.get_mut(&tid)
            && let Some(pos) = rt.drawings.iter().position(|d| d.id == sel)
        {
            if push_undo && !self.color_drag_undo_pushed {
                rt.undo_stack.push(rt.drawings.clone());
                rt.redo_stack.clear();
                self.color_drag_undo_pushed = true;
            }
            rt.drawings[pos].color = hex;
            rt.drawings[pos].updated_at = chrono::Utc::now().timestamp();
        }
    }

    pub fn commit_selected_drawing_color(&mut self) {
        self.color_drag_undo_pushed = false;
        if let Some(drw) = self.selected_drawing().cloned() {
            let _ = self.db.upsert_drawing(&drw);
        }
    }

    pub fn active_alerts_for_drawing(&self, drawing_id: &str) -> usize {
        self.alerts
            .iter()
            .filter(|a| {
                !a.deleted
                    && a.enabled
                    && a.effective_status() == AlertStatus::Active
                    && matches!(
                        a.effective_target(),
                        AlertTarget::Drawing { drawing_id: ref id, .. } if id == drawing_id
                    )
            })
            .count()
    }

    pub fn active_alert_count(&self) -> usize {
        self.alerts
            .iter()
            .filter(|a| !a.deleted && a.enabled && a.effective_status() == AlertStatus::Active)
            .count()
    }

    fn seed_alert_draft_price(&mut self) {
        let tid = self.workspace.active_tile_id.clone();
        let tile = self.active_tile().clone();
        let market = self.market_for_key(&tile.market_key);
        let live_p = self
            .runtimes
            .get(&tid)
            .and_then(|r| r.candles.last().map(|c| c.close))
            .or_else(|| self.tickers.get(&tile.market_key).map(|s| s.last_price))
            .unwrap_or(0.0);
        if live_p > 0.0 {
            let dec = market.price_decimals as usize;
            self.alert_draft.price_input = TextEdit::new(format!("{live_p:.dec$}"));
        }
        // Default EMA periods from active chart indicators
        let visible_emas: Vec<usize> = self
            .workspace
            .indicators
            .emas
            .iter()
            .filter(|e| e.visible)
            .map(|e| e.period)
            .collect();
        if let Some(&p0) = visible_emas.first() {
            self.alert_draft.ema_period = p0;
            self.alert_draft.ema_fast = p0;
        }
        if let Some(&p1) = visible_emas.get(1) {
            self.alert_draft.ema_slow = p1;
        }
        self.alert_draft.rsi_period = self.workspace.indicators.rsi_pane.period;
    }

    pub fn open_alerts_modal(&mut self, default_tab: AlertModalTab) {
        self.drawing_popover = DrawingPopover::None;
        self.open_tool_flyout = None;
        self.alert_modal_tab = default_tab;
        self.unread_alert_count = 0;
        self.seed_alert_draft_price();
        // If no drawing is currently chosen, pick the first alertable drawing on the active chart
        if self.alert_draft.drawing_id.is_none() {
            let tid = self.workspace.active_tile_id.clone();
            if let Some(drw) = self
                .runtimes
                .get(&tid)
                .and_then(|r| r.drawings.iter().find(|d| !d.deleted && is_alertable_drawing(d)))
                .cloned()
            {
                self.alert_draft.drawing_id = Some(drw.id);
                self.alert_draft.drawing_sub_target = default_sub_target_for_drawing(&drw.geometry);
            }
        }
        self.modal = ActiveModal::AlertsModal;
    }

    pub fn open_drawing_alarm(&mut self, drawing_id: &str) {
        self.drawing_popover = DrawingPopover::None;
        self.open_tool_flyout = None;
        self.unread_alert_count = 0;
        self.seed_alert_draft_price();
        let tid = self.workspace.active_tile_id.clone();
        if let Some(drw) = self
            .runtimes
            .get(&tid)
            .and_then(|r| r.drawings.iter().find(|d| d.id == drawing_id && !d.deleted))
            .cloned()
        {
            self.alert_draft.tab = AlertDraftTab::Drawing;
            self.alert_draft.drawing_id = Some(drw.id.clone());
            self.alert_draft.drawing_sub_target = default_sub_target_for_drawing(&drw.geometry);
            self.alert_draft.condition = AlertCrossingCondition::Crossing;
            self.alert_draft.name_input = TextEdit::new(
                drw.label
                    .clone()
                    .unwrap_or_else(|| format!("{} Alarm", drawing_kind_slug(&drw.geometry).to_uppercase())),
            );
        }
        self.alert_modal_tab = AlertModalTab::Create;
        self.modal = ActiveModal::AlertsModal;
    }

    pub fn open_indicator_alarm(&mut self, kind: AlertIndicatorKind) {
        self.drawing_popover = DrawingPopover::None;
        self.open_tool_flyout = None;
        self.unread_alert_count = 0;
        self.seed_alert_draft_price();
        self.alert_draft.tab = AlertDraftTab::Indicator;
        self.alert_draft.indicator_kind = kind;
        self.alert_draft.condition = AlertCrossingCondition::CrossingUp;
        self.alert_draft.name_input = TextEdit::default();
        self.alert_draft.osc_threshold_input = TextEdit::new(match kind {
            AlertIndicatorKind::RsiThreshold => "30",
            AlertIndicatorKind::VmcOsc => "0",
            _ => "0",
        });
        self.alert_modal_tab = AlertModalTab::Create;
        self.modal = ActiveModal::AlertsModal;
    }

    pub fn create_alert_from_draft(&mut self) {
        let tile = self.active_tile().clone();
        let tid = tile.id.clone();
        let mkey = tile.market_key.clone();
        let tf = tile.timeframe.clone();
        let d = self.alert_draft.clone();

        let target = match d.tab {
            AlertDraftTab::Price => {
                let Ok(price) = d.price_input.text.trim().replace(',', "").parse::<f64>() else {
                    self.toast("Enter a valid target price");
                    return;
                };
                if !price.is_finite() || price <= 0.0 {
                    self.toast("Target price must be greater than 0");
                    return;
                }
                AlertTarget::Price {
                    price,
                    condition: d.condition,
                }
            }
            AlertDraftTab::Drawing => {
                let Some(drw_id) = d.drawing_id.clone() else {
                    self.toast("Draw a trendline, horizontal line, channel, fib, or box first");
                    return;
                };
                let drw_kind = self
                    .runtimes
                    .get(&tid)
                    .and_then(|r| r.drawings.iter().find(|x| x.id == drw_id))
                    .map(|x| drawing_kind_slug(&x.geometry).to_string())
                    .unwrap_or_else(|| "line".to_string());
                AlertTarget::Drawing {
                    drawing_id: drw_id,
                    drawing_kind: drw_kind,
                    sub_target: d.drawing_sub_target,
                    fib_ratio: (d.drawing_sub_target == DrawingAlertSubTarget::FibLevel)
                        .then_some(d.fib_ratio),
                    condition: d.condition,
                }
            }
            AlertDraftTab::Indicator => match d.indicator_kind {
                AlertIndicatorKind::EmaPrice => AlertTarget::EmaPrice {
                    ema_id: format!("ema-{}", d.ema_period),
                    period: d.ema_period.max(1),
                    source: PriceSource::Close,
                    condition: d.condition,
                },
                AlertIndicatorKind::EmaCross => AlertTarget::EmaCross {
                    fast_ema_id: format!("ema-{}", d.ema_fast),
                    fast_period: d.ema_fast.max(1),
                    slow_ema_id: format!("ema-{}", d.ema_slow),
                    slow_period: d.ema_slow.max(2),
                    condition: d.condition,
                },
                AlertIndicatorKind::Vrvp => AlertTarget::Vrvp {
                    level: d.vrvp_level,
                    condition: d.condition,
                },
                AlertIndicatorKind::VmcSignal => AlertTarget::VmcSignal {
                    signal: d.vmc_signal,
                },
                AlertIndicatorKind::VmcOsc => {
                    let thr = d
                        .osc_threshold_input
                        .text
                        .trim()
                        .parse::<f64>()
                        .unwrap_or(0.0);
                    AlertTarget::VmcOsc {
                        metric: d.vmc_metric,
                        condition: d.condition,
                        threshold: thr,
                    }
                }
                AlertIndicatorKind::VmcStochCross => AlertTarget::VmcStochCross {
                    condition: d.condition,
                },
                AlertIndicatorKind::RsiThreshold => {
                    let thr = d
                        .osc_threshold_input
                        .text
                        .trim()
                        .parse::<f64>()
                        .unwrap_or(30.0)
                        .clamp(1.0, 99.0);
                    AlertTarget::RsiThreshold {
                        period: d.rsi_period.max(2),
                        condition: d.condition,
                        threshold: thr,
                    }
                }
                AlertIndicatorKind::SupertrendFlip => AlertTarget::SupertrendFlip {
                    bullish_only: d.supertrend_dir,
                },
            },
        };

        let now = chrono::Utc::now().timestamp();
        let id = format!(
            "al-{}-{}",
            now,
            chrono::Utc::now().timestamp_subsec_nanos() & 0xFFFF
        );
        let mut alert = PriceAlert::new_with_target(id, mkey, tf, target, d.frequency);
        alert.name = d.name_input.text.trim().to_string();
        alert.note = d.note_input.text.trim().to_string();
        alert.sound = d.sound;
        alert.desktop_notify = d.desktop_notify;
        let wh = d.webhook_input.text.trim().to_string();
        alert.webhook_url = wh;
        alert.color = "#F59E0B".into();

        let _ = self.db.upsert_alert(&alert);
        self.alerts.insert(0, alert);
        self.alert_draft.name_input = TextEdit::default();
        self.alert_draft.note_input = TextEdit::default();
        self.alert_modal_tab = AlertModalTab::Active;
        self.toast("Alarm armed");
        self.evaluate_live_alerts();
    }

    pub fn toggle_alert_pause(&mut self, alert_id: &str) {
        let now = chrono::Utc::now().timestamp();
        if let Some(a) = self.alerts.iter_mut().find(|x| x.id == alert_id) {
            let next = match a.effective_status() {
                AlertStatus::Active => AlertStatus::Paused,
                AlertStatus::Paused | AlertStatus::Triggered | AlertStatus::Expired => {
                    AlertStatus::Active
                }
            };
            a.status = next;
            a.enabled = next == AlertStatus::Active;
            if next == AlertStatus::Active {
                a.triggered_at = None;
                self.alert_runtime.remove(alert_id);
            }
            a.updated_at = now;
            let _ = self.db.upsert_alert(a);
        }
    }

    pub fn delete_alert(&mut self, alert_id: &str) {
        self.alerts.retain(|x| x.id != alert_id);
        self.alert_runtime.remove(alert_id);
        let _ = self.db.soft_delete_alert(alert_id);
        self.toast("Alarm deleted");
    }

    pub fn clear_alert_logs(&mut self) {
        self.alert_logs.clear();
        self.unread_alert_count = 0;
        let _ = self.db.clear_alert_logs();
    }

    pub fn evaluate_live_alerts(&mut self) {
        if self.demo_mode || self.alerts.is_empty() {
            return;
        }
        let now_sec = chrono::Utc::now().timestamp();
        let mut fired_events = Vec::new();
        let mut evaluated_markets = std::collections::HashSet::new();

        // 1. Evaluate every open chart tile with full candles, drawings & indicators
        let tiles = self.workspace.tiles.clone();
        for tile in &tiles {
            let Some(rt) = self.runtimes.get(&tile.id) else {
                continue;
            };
            let live_price = rt
                .candles
                .last()
                .map(|c| c.close)
                .or_else(|| self.tickers.get(&tile.market_key).map(|s| s.last_price))
                .unwrap_or(0.0);
            if live_price <= 0.0 {
                continue;
            }
            let market = self.market_for_key(&tile.market_key);
            let vmc_ref = (!rt.vmc.bars.is_empty()).then_some(&rt.vmc);
            let st_ref = (!rt.supertrend.line.is_empty()).then_some(&rt.supertrend);
            let ctx = AlertEvalContext {
                market_key: &tile.market_key,
                timeframe: Some(&tile.timeframe),
                live_price,
                now_sec,
                price_decimals: market.price_decimals,
                candles: &rt.candles,
                drawings: &rt.drawings,
                indicators: &self.workspace.indicators,
                vmc_result: vmc_ref,
                vrvp_profile: None,
                ema_series: &rt.ema_series,
                supertrend: st_ref,
            };
            fired_events.extend(evaluate_alerts_for_context(
                &self.alerts,
                &ctx,
                &mut self.alert_runtime,
            ));
            evaluated_markets.insert(tile.market_key.clone());
        }

        // 2. Also evaluate Price + Drawing alerts for background watchlist markets with fresh tickers
        let bg_markets: Vec<String> = self
            .alerts
            .iter()
            .filter(|a| {
                !a.deleted
                    && a.enabled
                    && a.effective_status() == AlertStatus::Active
                    && !evaluated_markets.contains(&a.market_key)
            })
            .map(|a| a.market_key.clone())
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();

        for mkey in bg_markets {
            let Some(snap) = self.tickers.get(&mkey) else {
                continue;
            };
            if snap.last_price <= 0.0 {
                continue;
            }
            let drawings = self.db.load_drawings(&mkey).unwrap_or_default();
            let ctx = AlertEvalContext {
                market_key: &mkey,
                timeframe: None,
                live_price: snap.last_price,
                now_sec,
                price_decimals: snap.price_decimals,
                candles: &[],
                drawings: &drawings,
                indicators: &self.workspace.indicators,
                vmc_result: None,
                vrvp_profile: None,
                ema_series: &[],
                supertrend: None,
            };
            fired_events.extend(evaluate_alerts_for_context(
                &self.alerts,
                &ctx,
                &mut self.alert_runtime,
            ));
        }

        if fired_events.is_empty() {
            return;
        }

        for ev in fired_events {
            let mut sound = AlertSoundKind::Chime;
            let mut desktop_notify = true;
            let mut webhook_url: Option<String> = None;

            if let Some(alert) = self.alerts.iter_mut().find(|a| a.id == ev.alert_id) {
                alert.status = ev.next_status;
                alert.enabled = ev.next_status == AlertStatus::Active;
                alert.triggered_at = Some(now_sec);
                alert.trigger_count = alert.trigger_count.saturating_add(1);
                alert.last_trigger_price = Some(ev.trigger_price);
                alert.last_trigger_bar_time = Some(ev.bar_time);
                alert.updated_at = now_sec;
                sound = alert.sound;
                desktop_notify = alert.desktop_notify;
                webhook_url = (!alert.webhook_url.trim().is_empty())
                    .then(|| alert.webhook_url.clone());
                let _ = self.db.upsert_alert(alert);
            }

            let _ = self.db.insert_alert_log(&ev.log);
            self.alert_logs.insert(0, ev.log.clone());
            if self.alert_logs.len() > 200 {
                self.alert_logs.truncate(200);
            }
            if self.modal != ActiveModal::AlertsModal {
                self.unread_alert_count = self.unread_alert_count.saturating_add(1);
            }
            self.toast(format!("Alarm: {}", ev.log.message));
            self.dispatch_alert_notifications(&ev.log, sound, desktop_notify, webhook_url);
        }
    }

    fn dispatch_alert_notifications(
        &self,
        log: &AlertTriggerLog,
        sound: AlertSoundKind,
        desktop_notify: bool,
        webhook_url: Option<String>,
    ) {
        if rune::is_headless() {
            return;
        }
        // Native Linux desktop notification (Hyprland / mako / dunst / swaync)
        if desktop_notify {
            let title = format!("OmaCharts Alarm · {}", log.alert_name);
            let body = log.message.clone();
            std::thread::spawn(move || {
                let _ = std::process::Command::new("notify-send")
                    .args(["-a", "OmaCharts", "-u", "normal", &title, &body])
                    .status();
            });
        }
        // Synthesized TradingView-style chime via PipeWire / PulseAudio
        if sound != AlertSoundKind::None {
            let wav = synthesize_alert_wav(sound);
            if !wav.is_empty() {
                std::thread::spawn(move || {
                    let path = std::env::temp_dir().join(format!(
                        "omacharts-alarm-{}.wav",
                        chrono::Utc::now().timestamp_subsec_nanos()
                    ));
                    if std::fs::write(&path, &wav).is_ok() {
                        let ok = std::process::Command::new("pw-play")
                            .arg(&path)
                            .status()
                            .map(|s| s.success())
                            .unwrap_or(false);
                        if !ok {
                            let _ = std::process::Command::new("paplay").arg(&path).status();
                        }
                        let _ = std::fs::remove_file(&path);
                    }
                });
            }
        }
        // Optional Discord / Slack / JSON webhook
        if let Some(url) = webhook_url {
            let client = self.engine.client().clone();
            let log_c = log.clone();
            self.rt.spawn(async move {
                let _ = send_alert_webhook(&client, &url, &log_c).await;
            });
        }
    }

    pub fn undo_drawing(&mut self) {
        let tid = self.workspace.active_tile_id.clone();
        let mkey = self.active_tile().market_key.clone();
        if let Some(rt) = self.runtimes.get_mut(&tid)
            && let Some(prev) = rt.undo_stack.pop()
        {
            rt.redo_stack.push(rt.drawings.clone());
            rt.drawings = prev.clone();
            let _ = self.db.clear_drawings_for_market(&mkey);
            for d in &prev {
                let _ = self.db.upsert_drawing(d);
            }
        }
    }

    pub fn redo_drawing(&mut self) {
        let tid = self.workspace.active_tile_id.clone();
        let mkey = self.active_tile().market_key.clone();
        if let Some(rt) = self.runtimes.get_mut(&tid)
            && let Some(next) = rt.redo_stack.pop()
        {
            rt.undo_stack.push(rt.drawings.clone());
            rt.drawings = next.clone();
            let _ = self.db.clear_drawings_for_market(&mkey);
            for d in &next {
                let _ = self.db.upsert_drawing(d);
            }
        }
    }

    pub fn clear_active_drawings(&mut self) {
        let tid = self.workspace.active_tile_id.clone();
        let mkey = self.active_tile().market_key.clone();
        if let Some(rt) = self.runtimes.get_mut(&tid) {
            if !rt.drawings.is_empty() {
                rt.undo_stack.push(rt.drawings.clone());
                rt.redo_stack.clear();
                rt.drawings.clear();
            }
        }
        self.selected_drawing_id = None;
        let _ = self.db.clear_drawings_for_market(&mkey);
        self.toast("Cleared chart drawings");
    }

    pub fn apply_theme(&mut self) {
        self.theme = OmaTheme::from_config(&self.workspace.theme);
        self.theme_bg_input = TextEdit::new(color_to_hex6(self.theme.bg));
        self.theme_accent_input = TextEdit::new(self.theme.accent_hex.clone());
        self.theme_bull_input = TextEdit::new(color_to_hex6(self.theme.bull));
        self.theme_bear_input = TextEdit::new(color_to_hex6(self.theme.bear));
        self.save_workspace();
    }

    pub fn set_theme_preset(&mut self, preset: ThemePreset) {
        self.workspace.theme = ThemeConfig {
            preset,
            ..ThemeConfig::default()
        };
        self.apply_theme();
        self.toast(format!("Theme: {}", preset.label()));
    }

    pub fn reset_theme_custom_colors(&mut self) {
        let preset = self.workspace.theme.preset;
        self.workspace.theme = ThemeConfig {
            preset,
            ..ThemeConfig::default()
        };
        self.apply_theme();
        self.toast("Reset custom colors");
    }

    pub fn apply_custom_theme_hexes(&mut self) {
        let clean = |s: &str| -> Option<String> {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return None;
            }
            let normalized = if trimmed.starts_with('#') {
                trimmed.to_uppercase()
            } else {
                format!("#{}", trimmed.to_uppercase())
            };
            rune::color::hex(&normalized).map(|_| normalized)
        };
        if let Some(bg) = clean(&self.theme_bg_input.text) {
            self.workspace.theme.custom_bg = Some(bg);
        }
        if let Some(acc) = clean(&self.theme_accent_input.text) {
            self.workspace.theme.custom_accent = Some(acc);
        }
        if let Some(bull) = clean(&self.theme_bull_input.text) {
            self.workspace.theme.custom_bull = Some(bull);
        }
        if let Some(bear) = clean(&self.theme_bear_input.text) {
            self.workspace.theme.custom_bear = Some(bear);
        }
        self.apply_theme();
        self.toast("Applied custom palette");
    }

    pub fn set_candle_style(&mut self, style: CandleStyle) {
        self.active_tile_mut().candle_style = style;
        self.save_workspace();
        self.toast(format!("Chart type: {}", style.short_label()));
    }

    pub fn poll(&mut self, now: f64) -> bool {
        self.clock_now = now;
        let mut dirty = false;

        if let Some((_, exp)) = &self.status_toast
            && now >= *exp
        {
            self.status_toast = None;
            dirty = true;
        }

        if !self.demo_mode && !rune::is_headless() && self.workspace.indicators.show_countdown {
            let sec = chrono::Utc::now().timestamp();
            if sec != self.last_sec_tick {
                self.last_sec_tick = sec;
                dirty = true;
            }
        }

        if now - self.last_theme_poll >= 1.0 {
            self.last_theme_poll = now;
            if self.theme.poll_reload(&self.workspace.theme) {
                self.theme_bg_input = TextEdit::new(color_to_hex6(self.theme.bg));
                self.theme_accent_input = TextEdit::new(self.theme.accent_hex.clone());
                self.theme_bull_input = TextEdit::new(color_to_hex6(self.theme.bull));
                self.theme_bear_input = TextEdit::new(color_to_hex6(self.theme.bear));
                dirty = true;
            }
        }

        if !self.demo_mode && !rune::is_headless() && now - self.last_ticker_poll >= 15.0 {
            self.last_ticker_poll = now;
            self.request_watchlist_tickers();
            // Keep active non-Strike charts (OKX, Hyperliquid, Coinbase, Yahoo, DEX) live too
            let active = self.active_tile().clone();
            if !active.market_key.starts_with("strike:") {
                self.request_recent_candles_reconcile(&active.id);
            }
        }

        let mut data_changed = false;
        while let Ok(ev) = self.ev_rx.try_recv() {
            dirty = true;
            match ev {
                BgEvent::SyncServerBound(port) => {
                    self.sync_port = port;
                }
                BgEvent::LogoReady { slug, path } => {
                    if let Some(cache) = &self.image_cache {
                        self.loaded_logos.insert(slug, cache.file(path, 32.0, 2.0));
                    }
                }
                BgEvent::CatalogLoaded(list) => {
                    self.catalog = list;
                    if self.search_results.is_empty() {
                        self.search_results = self.catalog.iter().take(50).cloned().collect();
                    }
                    self.request_watchlist_tickers();
                    self.prefetch_watchlist_logos();
                }
                BgEvent::CandlesLoaded {
                    tile_id,
                    market_key,
                    timeframe,
                    price_type,
                    candles,
                } => {
                    data_changed = true;
                    let matches = self
                        .workspace
                        .tiles
                        .iter()
                        .find(|t| t.id == tile_id)
                        .map(|t| {
                            t.market_key == market_key
                                && t.timeframe == timeframe
                                && t.strike_price_type == price_type
                        })
                        .unwrap_or(false);
                    if !matches {
                        continue;
                    }
                    let live_override = self.tickers.get(&market_key).and_then(|snap| {
                        match price_type {
                            StrikePriceType::Mark => snap.mark_price.filter(|p| *p > 0.0),
                            StrikePriceType::Index => snap.index_price.filter(|p| *p > 0.0),
                            StrikePriceType::Last => None,
                        }
                    });
                    let now_sec = chrono::Utc::now().timestamp();
                    let now_bucket = align_bar_open(now_sec, &timeframe);
                    if let Some(rt) = self.runtimes.get_mut(&tile_id) {
                        rt.loading = false;
                        match candles {
                            Ok(bars) => {
                                let cache_iv =
                                    cache_interval_key(&market_key, &timeframe, price_type);
                                let _ = self.db.cache_candles(&market_key, &cache_iv, &bars);
                                let had_bars = !rt.candles.is_empty();
                                // Preserve any deeper historical bars already hydrated from SQLite cache!
                                if let Some(first_fresh) = bars.first().map(|c| c.time) {
                                    let mut merged: Vec<Candle> = rt
                                        .candles
                                        .iter()
                                        .filter(|c| c.time < first_fresh)
                                        .cloned()
                                        .collect();
                                    merged.extend(bars);
                                    merged.sort_by_key(|c| c.time);
                                    merged.dedup_by_key(|c| c.time);
                                    rt.candles = merged;
                                } else {
                                    rt.candles = bars;
                                }
                                // Immediately align live bar with freshest Mark/Index tick on frame 1
                                if let (Some(live_p), Some(bucket_t)) = (live_override, now_bucket)
                                    && let Some(last) = rt.candles.last_mut()
                                {
                                    if bucket_t > last.time {
                                        let open = last.close;
                                        rt.candles.push(Candle {
                                            time: bucket_t,
                                            open,
                                            high: open.max(live_p),
                                            low: open.min(live_p),
                                            close: live_p,
                                            volume: 0.0,
                                            quote_volume: 0.0,
                                            taker_buy_volume: 0.0,
                                            trades: 0,
                                            global_volume: None,
                                        });
                                    } else if bucket_t == last.time {
                                        last.close = live_p;
                                        last.high = last.high.max(live_p);
                                        last.low = last.low.min(live_p);
                                    }
                                }
                                rt.error = None;
                                recompute_tile_indicators(rt, &self.workspace.indicators);
                                if !had_bars {
                                    fit_tile_viewport(rt);
                                }
                            }
                            Err(err) => {
                                rt.error = Some(err);
                            }
                        }
                    }
                    self.maybe_backfill_history(&tile_id);
                }
                BgEvent::OlderCandlesLoaded {
                    tile_id,
                    market_key,
                    timeframe,
                    price_type,
                    candles,
                } => {
                    let matches = self
                        .workspace
                        .tiles
                        .iter()
                        .find(|t| t.id == tile_id)
                        .map(|t| {
                            t.market_key == market_key
                                && t.timeframe == timeframe
                                && t.strike_price_type == price_type
                        })
                        .unwrap_or(false);
                    if !matches {
                        continue;
                    }
                    let mut should_chain = false;
                    if let Some(rt) = self.runtimes.get_mut(&tile_id) {
                        rt.loading_older = false;
                        match candles {
                            Ok(older) => {
                                let oldest_cur = rt.candles.first().map(|c| c.time).unwrap_or(i64::MAX);
                                let mut fresh_older: Vec<Candle> =
                                    older.into_iter().filter(|c| c.time < oldest_cur).collect();
                                if fresh_older.is_empty() {
                                    rt.history_exhausted = true;
                                } else {
                                    let cache_iv =
                                        cache_interval_key(&market_key, &timeframe, price_type);
                                    let _ = self.db.cache_candles(&market_key, &cache_iv, &fresh_older);
                                    fresh_older.extend(std::mem::take(&mut rt.candles));
                                    fresh_older.sort_by_key(|c| c.time);
                                    fresh_older.dedup_by_key(|c| c.time);
                                    // Because right_offset anchors to base_index = len - 1,
                                    // prepending older bars keeps the visible frame 100% locked!
                                    rt.candles = fresh_older;
                                    recompute_tile_indicators(rt, &self.workspace.indicators);
                                    should_chain = true;
                                }
                            }
                            Err(_) => {
                                // Transient error: brief retry backoff instead of permanently locking scroll-back!
                                rt.older_retry_after = self.clock_now + 2.0;
                            }
                        }
                    }
                    if should_chain {
                        self.maybe_backfill_history(&tile_id);
                    }
                }
                BgEvent::RecentCandlesSynced {
                    tile_id,
                    market_key,
                    timeframe,
                    price_type,
                    candles,
                } => {
                    let matches = self
                        .workspace
                        .tiles
                        .iter()
                        .find(|t| t.id == tile_id)
                        .map(|t| {
                            t.market_key == market_key
                                && t.timeframe == timeframe
                                && t.strike_price_type == price_type
                        })
                        .unwrap_or(false);
                    if !matches || candles.is_empty() {
                        continue;
                    }
                    let cache_iv = cache_interval_key(&market_key, &timeframe, price_type);
                    let _ = self.db.cache_candles(&market_key, &cache_iv, &candles);
                    let now_bucket = align_bar_open(chrono::Utc::now().timestamp(), &timeframe);
                    let live_override = self.tickers.get(&market_key).and_then(|snap| {
                        match price_type {
                            StrikePriceType::Mark => snap.mark_price.filter(|p| *p > 0.0),
                            StrikePriceType::Index => snap.index_price.filter(|p| *p > 0.0),
                            StrikePriceType::Last => None,
                        }
                    });
                    if let Some(rt) = self.runtimes.get_mut(&tile_id) {
                        for fresh in candles {
                            if let Some(slot) = rt.candles.iter_mut().find(|c| c.time == fresh.time) {
                                *slot = fresh;
                            } else if rt
                                .candles
                                .last()
                                .map(|c| fresh.time > c.time)
                                .unwrap_or(true)
                            {
                                rt.candles.push(fresh);
                            }
                        }
                        rt.candles.sort_by_key(|c| c.time);
                        rt.candles.dedup_by_key(|c| c.time);
                        // Re-apply latest live tick on the open bar so the live close never steps back
                        if let (Some(live_p), Some(bucket_t)) = (live_override, now_bucket)
                            && let Some(last) = rt.candles.last_mut()
                            && last.time == bucket_t
                        {
                            last.close = live_p;
                            last.high = last.high.max(live_p);
                            last.low = last.low.min(live_p);
                        }
                        recompute_tile_indicators(rt, &self.workspace.indicators);
                    }
                    data_changed = true;
                }
                BgEvent::TickersLoaded(snaps) => {
                    for s in snaps {
                        self.tickers.insert(s.market_key.clone(), s);
                    }
                    data_changed = true;
                }
                BgEvent::SearchResults { seq, results } => {
                    if seq == self.search_seq {
                        self.search_results = results;
                    }
                }
                BgEvent::StrikeWs(ws_ev) => {
                    self.apply_strike_ws(ws_ev);
                    data_changed = true;
                }
            }
        }

        if !self.demo_mode && (data_changed || now - self.last_alert_eval >= 1.0) {
            self.last_alert_eval = now;
            let prev_logs = self.alert_logs.len();
            self.evaluate_live_alerts();
            if self.alert_logs.len() != prev_logs {
                dirty = true;
            }
        }

        dirty
    }

    pub(crate) fn apply_strike_ws(&mut self, ev: StrikeWsEvent) {
        match ev {
            StrikeWsEvent::Connected(ok) => {
                self.ws_connected = ok;
            }
            StrikeWsEvent::MarkUpdate {
                symbol,
                mark_price,
                index_price,
                funding_rate,
            } => {
                let key = format!("strike:{symbol}");
                let now_sec = chrono::Utc::now().timestamp();
                if let Some(snap) = self.tickers.get_mut(&key) {
                    if mark_price > 0.0 {
                        snap.mark_price = Some(mark_price);
                        snap.last_price = mark_price;
                        if snap.open_24h > 0.0 {
                            snap.change_24h = mark_price - snap.open_24h;
                            snap.change_pct_24h = (snap.change_24h / snap.open_24h) * 100.0;
                        }
                    }
                    if index_price > 0.0 {
                        snap.index_price = Some(index_price);
                    }
                    snap.funding_rate = Some(funding_rate);
                    snap.updated_at_sec = now_sec;
                }
                // Update EVERY matching Strike tile in Mark or Index mode, cleanly opening new
                // timeframe buckets (both native and custom!) without ever touching Last-trade wicks!
                let tiles_snapshot: Vec<(String, String, StrikePriceType)> = self
                    .workspace
                    .tiles
                    .iter()
                    .filter(|t| t.market_key == key && t.strike_price_type != StrikePriceType::Last)
                    .map(|t| (t.id.clone(), t.timeframe.clone(), t.strike_price_type))
                    .collect();

                let mut to_reconcile: Vec<String> = Vec::new();
                for (tid, tf, ptype) in tiles_snapshot {
                    let live_p = match ptype {
                        StrikePriceType::Mark => mark_price,
                        StrikePriceType::Index => index_price,
                        StrikePriceType::Last => 0.0,
                    };
                    if live_p <= 0.0 {
                        continue;
                    }
                    let Some(bucket_t) = align_bar_open(now_sec, &tf) else {
                        continue;
                    };
                    if let Some(rt) = self.runtimes.get_mut(&tid)
                        && !rt.loading
                        && let Some(last) = rt.candles.last_mut()
                    {
                        if bucket_t > last.time {
                            let open = last.close;
                            rt.candles.push(Candle {
                                time: bucket_t,
                                open,
                                high: open.max(live_p),
                                low: open.min(live_p),
                                close: live_p,
                                volume: 0.0,
                                quote_volume: 0.0,
                                taker_buy_volume: 0.0,
                                trades: 0,
                                global_volume: None,
                            });
                            if rt.right_offset < 0.0 {
                                rt.right_offset -= 1.0;
                            }
                            if rt.candles.len() > 25_000 {
                                rt.candles.remove(0);
                            }
                            to_reconcile.push(tid.clone());
                        } else if bucket_t == last.time {
                            last.close = live_p;
                            if live_p > last.high {
                                last.high = live_p;
                            }
                            if live_p < last.low {
                                last.low = live_p;
                            }
                        }
                        recompute_tile_indicators(rt, &self.workspace.indicators);
                    }
                }
                for tid in to_reconcile {
                    self.request_recent_candles_reconcile(&tid);
                }
            }
            StrikeWsEvent::KlineUpdate {
                symbol,
                interval: _,
                candle,
            } => {
                // Strike WS `kline_*` broadcasts LAST-TRADE OHLCV.
                // NEVER inject Last-trade OHLC/wicks into Mark or Index charts — only update volume there!
                let key = format!("strike:{symbol}");
                let tiles_snapshot: Vec<(String, String, StrikePriceType)> = self
                    .workspace
                    .tiles
                    .iter()
                    .filter(|t| t.market_key == key)
                    .map(|t| (t.id.clone(), t.timeframe.clone(), t.strike_price_type))
                    .collect();

                for (tid, tf, ptype) in tiles_snapshot {
                    let Some(bucket_t) = align_bar_open(candle.time, &tf) else {
                        continue;
                    };
                    if let Some(rt) = self.runtimes.get_mut(&tid)
                        && !rt.loading
                        && let Some(last) = rt.candles.last_mut()
                    {
                        if ptype == StrikePriceType::Last {
                            if last.time == bucket_t {
                                last.high = last.high.max(candle.high);
                                last.low = last.low.min(candle.low);
                                last.close = candle.close;
                                last.volume = last.volume.max(candle.volume);
                                last.quote_volume = last.quote_volume.max(candle.quote_volume);
                                last.taker_buy_volume =
                                    last.taker_buy_volume.max(candle.taker_buy_volume);
                                last.trades = last.trades.max(candle.trades);
                                recompute_tile_indicators(rt, &self.workspace.indicators);
                            } else if bucket_t > last.time {
                                rt.candles.push(Candle {
                                    time: bucket_t,
                                    open: candle.open,
                                    high: candle.high,
                                    low: candle.low,
                                    close: candle.close,
                                    volume: candle.volume,
                                    quote_volume: candle.quote_volume,
                                    taker_buy_volume: candle.taker_buy_volume,
                                    trades: candle.trades,
                                    global_volume: None,
                                });
                                if rt.right_offset < 0.0 {
                                    rt.right_offset -= 1.0;
                                }
                                if rt.candles.len() > 25_000 {
                                    rt.candles.remove(0);
                                }
                                recompute_tile_indicators(rt, &self.workspace.indicators);
                            }
                        } else if last.time == bucket_t {
                            // Mark / Index mode: enrich volume ONLY — never contaminate OHLC with last-trade wicks!
                            last.volume = last.volume.max(candle.volume);
                            last.quote_volume = last.quote_volume.max(candle.quote_volume);
                            last.taker_buy_volume =
                                last.taker_buy_volume.max(candle.taker_buy_volume);
                            last.trades = last.trades.max(candle.trades);
                        }
                    }
                }
            }
            StrikeWsEvent::MiniTickerBatch(items) => {
                let now = chrono::Utc::now().timestamp();
                for (sym, close, open, qvol) in items {
                    let key = format!("strike:{sym}");
                    if let Some(snap) = self.tickers.get_mut(&key) {
                        if snap.mark_price.is_none() && close > 0.0 {
                            snap.last_price = close;
                        }
                        if open > 0.0 {
                            snap.open_24h = open;
                            snap.change_24h = snap.last_price - open;
                            snap.change_pct_24h = (snap.change_24h / open) * 100.0;
                        }
                        if qvol > 0.0 {
                            snap.quote_volume_24h = qvol;
                        }
                        snap.updated_at_sec = now;
                    }
                }
            }
        }
    }
}

pub fn recompute_tile_indicators(rt: &mut TileRuntime, cfg: &IndicatorConfig) {
    if rt.candles.is_empty() {
        rt.ema_series.clear();
        rt.sma_series.clear();
        rt.bollinger = BollingerResult::default();
        rt.vwap = VwapResult::default();
        rt.supertrend = SupertrendResult::default();
        rt.ichimoku = IchimokuResult::default();
        rt.psar.clear();
        rt.keltner = KeltnerResult::default();
        rt.vmc = VmcResult::default();
        rt.rsi_pane = RsiPaneResult::default();
        rt.macd = MacdResult::default();
        rt.stoch_rsi_pane = StochRsiResult::default();
        rt.squeeze = SqueezeResult::default();
        rt.atr_pane.clear();
        rt.adx = AdxResult::default();
        rt.cvd = CvdResult::default();
        return;
    }

    rt.ema_series = cfg
        .emas
        .iter()
        .filter(|e| e.visible)
        .map(|e| {
            let src: Vec<Option<f64>> = rt
                .candles
                .iter()
                .map(|c| {
                    Some(match e.source {
                        PriceSource::Close => c.close,
                        PriceSource::Open => c.open,
                        PriceSource::Hlc3 => (c.high + c.low + c.close) / 3.0,
                        PriceSource::Ohlc4 => (c.open + c.high + c.low + c.close) / 4.0,
                    })
                })
                .collect();
            (e.clone(), calc_ema(&src, e.period))
        })
        .collect();

    rt.sma_series = cfg
        .smas
        .iter()
        .filter(|s| s.visible)
        .map(|s| (s.clone(), compute_sma_series(&rt.candles, s)))
        .collect();

    rt.bollinger = if cfg.bollinger.enabled {
        compute_bollinger(&rt.candles, &cfg.bollinger)
    } else {
        BollingerResult::default()
    };
    rt.vwap = if cfg.vwap.enabled {
        compute_vwap(&rt.candles, &cfg.vwap)
    } else {
        VwapResult::default()
    };
    rt.supertrend = if cfg.supertrend.enabled {
        compute_supertrend(&rt.candles, &cfg.supertrend)
    } else {
        SupertrendResult::default()
    };
    rt.ichimoku = if cfg.ichimoku.enabled {
        compute_ichimoku(&rt.candles, &cfg.ichimoku)
    } else {
        IchimokuResult::default()
    };
    rt.psar = if cfg.psar.enabled {
        compute_psar(&rt.candles, &cfg.psar)
    } else {
        Vec::new()
    };
    rt.keltner = if cfg.keltner.enabled {
        compute_keltner(&rt.candles, &cfg.keltner)
    } else {
        KeltnerResult::default()
    };
    rt.vmc = if cfg.vmc.enabled {
        compute_vmc_cipher_b(&rt.candles, &cfg.vmc)
    } else {
        VmcResult::default()
    };
    rt.rsi_pane = if cfg.rsi_pane.enabled {
        compute_rsi_pane(&rt.candles, &cfg.rsi_pane)
    } else {
        RsiPaneResult::default()
    };
    rt.macd = if cfg.macd.enabled {
        compute_macd(&rt.candles, &cfg.macd)
    } else {
        MacdResult::default()
    };
    rt.stoch_rsi_pane = if cfg.stoch_rsi_pane.enabled {
        compute_stoch_rsi_pane(&rt.candles, &cfg.stoch_rsi_pane)
    } else {
        StochRsiResult::default()
    };
    rt.squeeze = if cfg.squeeze.enabled {
        compute_squeeze(&rt.candles, &cfg.squeeze)
    } else {
        SqueezeResult::default()
    };
    rt.atr_pane = if cfg.atr.enabled {
        compute_atr_pane(&rt.candles, &cfg.atr)
    } else {
        Vec::new()
    };
    rt.adx = if cfg.adx.enabled {
        compute_adx(&rt.candles, &cfg.adx)
    } else {
        AdxResult::default()
    };
    rt.cvd = if cfg.cvd.enabled {
        compute_cvd(&rt.candles)
    } else {
        CvdResult::default()
    };
}

pub fn fit_tile_viewport(rt: &mut TileRuntime) {
    let n = rt.candles.len();
    rt.auto_scale = true;
    rt.manual_price_range = None;
    // Leave 8 empty bars of breathing room on the right (TradingView `timeScale.rightOffset`)
    rt.right_offset = 8.0;
    let plot_w = (rt.main_size[0] - 86.0).max(240.0) as f64;
    if n == 0 {
        rt.bar_spacing = 8.5;
        return;
    }
    let target_bars = (n as f64 + rt.right_offset).clamp(24.0, 128.0);
    rt.bar_spacing = (plot_w / target_bars).clamp(5.0, 18.0);
}

fn detect_lan_ip() -> String {
    // Prefer Tailscale CGNAT address if reachable, else default LAN route (no packets leave host)
    for probe in ["100.100.100.100:80", "1.1.1.1:80"] {
        if let Ok(sock) = UdpSocket::bind("0.0.0.0:0")
            && sock.connect(probe).is_ok()
            && let Ok(addr) = sock.local_addr()
            && let IpAddr::V4(ip) = addr.ip()
            && !ip.is_loopback()
        {
            return ip.to_string();
        }
    }
    "127.0.0.1".to_string()
}

/// Deterministic rich demo scene for `--scene demo --snap ...` visual regression & verification.
pub fn seed_demo_scene(s: &mut AppState) {
    s.demo_mode = true;
    s.ws_connected = true;
    s.workspace.layout = LayoutMode::Single;
    s.workspace.active_tile_id = "tile-1".into();
    s.workspace.tiles[0].market_key = "strike:NIGHT-USD".into();
    s.workspace.tiles[0].timeframe = "3m".into();
    s.workspace.tiles[0].strike_price_type = StrikePriceType::Mark;
    s.workspace.tiles[0].candle_style = CandleStyle::Candles;
    s.workspace.tiles[0].log_scale = false;
    s.workspace.show_watchlist = true;

    let now = 1_795_950_000i64;
    let demo_markets = vec![
        MarketInfo {
            provider: ProviderId::Strike,
            symbol: "NIGHT-USD".into(),
            base_asset: "NIGHT".into(),
            quote_asset: "USD".into(),
            display_name: "Midnight Perpetual".into(),
            asset_class: AssetClass::CryptoPerp,
            tick_size: TickSize(0.00001),
            price_decimals: 5,
            okx_volume_symbol: Some("NIGHT-USDT-SWAP".into()),
            badge_color: badge_color_for_asset("NIGHT"),
        },
        MarketInfo {
            provider: ProviderId::Strike,
            symbol: "ADA-USD".into(),
            base_asset: "ADA".into(),
            quote_asset: "USD".into(),
            display_name: "Cardano Perpetual".into(),
            asset_class: AssetClass::CryptoPerp,
            tick_size: TickSize(0.0001),
            price_decimals: 4,
            okx_volume_symbol: Some("ADA-USDT-SWAP".into()),
            badge_color: badge_color_for_asset("ADA"),
        },
        MarketInfo {
            provider: ProviderId::Strike,
            symbol: "BTC-USD".into(),
            base_asset: "BTC".into(),
            quote_asset: "USD".into(),
            display_name: "Bitcoin Perpetual".into(),
            asset_class: AssetClass::CryptoPerp,
            tick_size: TickSize(0.1),
            price_decimals: 2,
            okx_volume_symbol: Some("BTC-USDT-SWAP".into()),
            badge_color: badge_color_for_asset("BTC"),
        },
        MarketInfo {
            provider: ProviderId::Strike,
            symbol: "SOL-USD".into(),
            base_asset: "SOL".into(),
            quote_asset: "USD".into(),
            display_name: "Solana Perpetual".into(),
            asset_class: AssetClass::CryptoPerp,
            tick_size: TickSize(0.01),
            price_decimals: 2,
            okx_volume_symbol: Some("SOL-USDT-SWAP".into()),
            badge_color: badge_color_for_asset("SOL"),
        },
        MarketInfo {
            provider: ProviderId::Yahoo,
            symbol: "NVDA".into(),
            base_asset: "NVDA".into(),
            quote_asset: "USD".into(),
            display_name: "NVIDIA Corp.".into(),
            asset_class: AssetClass::Equity,
            tick_size: TickSize(0.01),
            price_decimals: 2,
            okx_volume_symbol: None,
            badge_color: badge_color_for_asset("NVDA"),
        },
        MarketInfo {
            provider: ProviderId::Yahoo,
            symbol: "SPY".into(),
            base_asset: "SPY".into(),
            quote_asset: "USD".into(),
            display_name: "S&P 500 ETF".into(),
            asset_class: AssetClass::Index,
            tick_size: TickSize(0.01),
            price_decimals: 2,
            okx_volume_symbol: None,
            badge_color: badge_color_for_asset("SPY"),
        },
        MarketInfo {
            provider: ProviderId::Yahoo,
            symbol: "GC=F".into(),
            base_asset: "GC=F".into(),
            quote_asset: "USD".into(),
            display_name: "Gold Futures".into(),
            asset_class: AssetClass::Commodity,
            tick_size: TickSize(0.1),
            price_decimals: 2,
            okx_volume_symbol: None,
            badge_color: badge_color_for_asset("GC=F"),
        },
    ];
    s.catalog = demo_markets.clone();
    s.search_results = demo_markets;

    // Seed realistic watchlist snapshots matching user's portfolio
    let snaps = [
        ("strike:BTC-USD", ProviderId::Strike, "BTC-USD", "Bitcoin Perp", 60_673.27, 1299.93, 2.19, 2, "BTC"),
        ("strike:ADA-USD", ProviderId::Strike, "ADA-USD", "Cardano Perp", 0.1465, 0.0009, 0.62, 4, "ADA"),
        ("strike:NIGHT-USD", ProviderId::Strike, "NIGHT-USD", "Midnight Perp", 0.05554, 0.00288, 5.47, 5, "NIGHT"),
        ("strike:SOL-USD", ProviderId::Strike, "SOL-USD", "Solana Perp", 142.84, 4.92, 3.57, 2, "SOL"),
        ("yahoo:NVDA", ProviderId::Yahoo, "NVDA", "NVIDIA Corp.", 138.62, 2.41, 1.77, 2, "NVDA"),
        ("yahoo:SPY", ProviderId::Yahoo, "SPY", "S&P 500 ETF", 596.45, -1.85, -0.31, 2, "SPY"),
        ("yahoo:GC=F", ProviderId::Yahoo, "GC=F", "Gold Futures", 2684.50, 18.20, 0.68, 2, "GC=F"),
    ];
    for (key, prov, sym, name, p, chg, pct, dec, base) in snaps {
        s.tickers.insert(
            key.into(),
            TickerSnapshot {
                market_key: key.into(),
                provider: prov,
                symbol: sym.into(),
                display_name: name.into(),
                last_price: p,
                open_24h: p - chg,
                high_24h: p * 1.03,
                low_24h: p * 0.96,
                change_24h: chg,
                change_pct_24h: pct,
                quote_volume_24h: 18_450_000.0,
                mark_price: Some(p),
                index_price: Some(p * 0.9998),
                funding_rate: Some(0.0001),
                price_decimals: dec,
                badge_color: badge_color_for_asset(base),
                updated_at_sec: now,
            },
        );
    }

    // Generate 360 realistic 3m NIGHT-USD candles: accumulation -> strong impulse rally -> pullback!
    let total = 360usize;
    let mut candles = Vec::with_capacity(total);
    let mut price = 0.05240_f64;
    for i in 0..total {
        let t = now - ((total - 1 - i) as i64) * 180;
        let phase = i as f64;
        let drift = if i < 210 {
            (phase * 0.08).sin() * 0.00009
        } else if i < 260 {
            -0.00003 + (phase * 0.14).sin() * 0.00011
        } else if i < 328 {
            0.000088 + (phase * 0.27).sin() * 0.00028 + (phase * 0.62).cos() * 0.00014
        } else {
            -0.000055 + (phase * 0.35).sin() * 0.00022
        };
        let open = price;
        let close = (open + drift).clamp(0.0495, 0.0578);
        let wick_hi = ((phase * 1.73).sin().abs() * 0.00024 + 0.00006).max(0.00004);
        let wick_lo = ((phase * 2.19).cos().abs() * 0.00022 + 0.00005).max(0.00004);
        let high = open.max(close) + wick_hi;
        let low = open.min(close) - wick_lo;
        let vol = 38_000.0 + ((phase * 0.41).sin().abs() * 145_000.0)
            + if i >= 260 && i <= 332 { 110_000.0 } else { 0.0 };
        let buy_ratio = if close >= open { 0.64 } else { 0.36 };
        candles.push(Candle {
            time: t,
            open,
            high,
            low,
            close,
            volume: vol * 0.12,
            quote_volume: vol * close,
            taker_buy_volume: vol * 0.12 * buy_ratio,
            trades: 95,
            global_volume: Some(vol),
        });
        price = close;
    }

    let rt = s.runtimes.entry("tile-1".into()).or_default();
    rt.candles = candles.clone();
    recompute_tile_indicators(rt, &s.workspace.indicators);
    fit_tile_viewport(rt);

    // Add a clean rising trendline & Fib Golden Pocket drawing so drawings visibly render in --snap
    let p_lo_idx = 258;
    let p_hi_idx = 327;
    let p_end_idx = 352;
    rt.drawings = vec![
        Drawing {
            id: "demo-tl-1".into(),
            market_key: "strike:NIGHT-USD".into(),
            color: "#C084FC".into(),
            line_width: 1.8,
            line_style: LineStyleKind::Solid,
            locked: false,
            visible: true,
            label: Some("Support".into()),
            geometry: DrawingGeometry::Trendline {
                p1: ChartPoint {
                    time: candles[p_lo_idx].time,
                    price: candles[p_lo_idx].low,
                },
                p2: ChartPoint {
                    time: candles[p_end_idx].time,
                    price: candles[p_end_idx].low - 0.0003,
                },
                extend_left: false,
                extend_right: true,
            },
            updated_at: now,
            deleted: false,
        },
        Drawing {
            id: "demo-fib-1".into(),
            market_key: "strike:NIGHT-USD".into(),
            color: "#FACC15".into(),
            line_width: 1.2,
            line_style: LineStyleKind::Solid,
            locked: false,
            visible: true,
            label: None,
            geometry: DrawingGeometry::Fib {
                p1: ChartPoint {
                    time: candles[p_lo_idx].time,
                    price: candles[p_lo_idx].low,
                },
                p2: ChartPoint {
                    time: candles[p_hi_idx].time,
                    price: candles[p_hi_idx].high,
                },
                levels: default_fib_levels(),
                extend_right: true,
                fill_opacity: 0.08,
            },
            updated_at: now,
            deleted: false,
        },
    ];
}

pub fn seed_sync_scene(s: &mut AppState) {
    seed_demo_scene(s);
    s.set_theme_preset(ThemePreset::LavenderPlum);
    s.modal = ActiveModal::SyncModal;
}

pub fn seed_lavender_ha_scene(s: &mut AppState) {
    seed_demo_scene(s);
    s.set_theme_preset(ThemePreset::LavenderPlum);
    s.workspace.tiles[0].candle_style = CandleStyle::HeikinAshi;
    s.status_toast = None;
}

pub fn seed_light_scene(s: &mut AppState) {
    seed_demo_scene(s);
    s.set_theme_preset(ThemePreset::ClassicLight);
    s.status_toast = None;
}

pub fn seed_dark_scene(s: &mut AppState) {
    seed_demo_scene(s);
    s.set_theme_preset(ThemePreset::ClassicDark);
    s.status_toast = None;
}

pub fn seed_theme_modal_scene(s: &mut AppState) {
    seed_lavender_ha_scene(s);
    s.modal = ActiveModal::ThemeSettings;
}

pub fn seed_indicators_scene(s: &mut AppState) {
    seed_lavender_ha_scene(s);
    s.workspace.indicators.bollinger.enabled = true;
    s.workspace.indicators.vwap.enabled = true;
    s.workspace.indicators.supertrend.enabled = true;
    s.workspace.indicators.macd.enabled = true;
    s.workspace.indicators.squeeze.enabled = true;
    s.recompute_all_indicators();
    s.status_toast = None;
}

pub fn seed_indicators_modal_scene(s: &mut AppState) {
    seed_indicators_scene(s);
    s.indicator_tab = IndicatorTab::All;
    s.indicator_settings_id = None;
    s.indicator_search_input = TextEdit::default();
    s.vrvp_rows_input = TextEdit::new(s.workspace.indicators.vrvp.row_count.to_string());
    s.modal = ActiveModal::IndicatorSettings;
}

pub fn seed_drawing_edit_scene(s: &mut AppState) {
    seed_lavender_ha_scene(s);
    s.selected_drawing_id = Some("demo-tl-1".into());
    s.open_tool_flyout = Some((ToolGroup::Lines, 82.0));
    s.vrvp_rows_input = TextEdit::new(s.workspace.indicators.vrvp.row_count.to_string());
    s.status_toast = None;
}
