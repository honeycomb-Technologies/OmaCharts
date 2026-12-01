pub mod extras;
pub mod math;
pub mod vmc;
pub mod vrvp;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum PriceSource {
    #[default]
    Close,
    Open,
    Hlc3,
    Ohlc4,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmaConfig {
    pub id: String,
    pub period: usize,
    pub color: String,
    pub line_width: f32,
    pub source: PriceSource,
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmaConfig {
    pub id: String,
    pub period: usize,
    pub color: String,
    pub line_width: f32,
    #[serde(default)]
    pub source: PriceSource,
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BollingerConfig {
    pub enabled: bool,
    pub period: usize,
    pub mult: f64,
    pub color: String,
}

impl Default for BollingerConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            period: 20,
            mult: 2.0,
            color: "#A78BFA".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VwapConfig {
    pub enabled: bool,
    pub show_bands: bool,
    pub color: String,
}

impl Default for VwapConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            show_bands: true,
            color: "#F59E0B".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SupertrendConfig {
    pub enabled: bool,
    pub atr_period: usize,
    pub factor: f64,
}

impl Default for SupertrendConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            atr_period: 10,
            factor: 3.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct IchimokuConfig {
    pub enabled: bool,
    pub conversion_len: usize,
    pub base_len: usize,
    pub span_b_len: usize,
    pub displacement: usize,
}

impl Default for IchimokuConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            conversion_len: 9,
            base_len: 26,
            span_b_len: 52,
            displacement: 26,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PsarConfig {
    pub enabled: bool,
    pub start: f64,
    pub increment: f64,
    pub maximum: f64,
}

impl Default for PsarConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            start: 0.02,
            increment: 0.02,
            maximum: 0.20,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct KeltnerConfig {
    pub enabled: bool,
    pub ema_period: usize,
    pub atr_period: usize,
    pub mult: f64,
    pub color: String,
}

impl Default for KeltnerConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            ema_period: 20,
            atr_period: 10,
            mult: 2.0,
            color: "#38BDF8".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RsiPaneConfig {
    pub enabled: bool,
    pub period: usize,
    pub ma_period: usize,
}

impl Default for RsiPaneConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            period: 14,
            ma_period: 14,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MacdConfig {
    pub enabled: bool,
    pub fast_len: usize,
    pub slow_len: usize,
    pub signal_len: usize,
}

impl Default for MacdConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            fast_len: 12,
            slow_len: 26,
            signal_len: 9,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StochRsiPaneConfig {
    pub enabled: bool,
    pub rsi_len: usize,
    pub stoch_len: usize,
    pub smooth_k: usize,
    pub smooth_d: usize,
}

impl Default for StochRsiPaneConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            rsi_len: 14,
            stoch_len: 14,
            smooth_k: 3,
            smooth_d: 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SqueezeConfig {
    pub enabled: bool,
    pub bb_len: usize,
    pub bb_mult: f64,
    pub kc_len: usize,
    pub kc_mult: f64,
}

impl Default for SqueezeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            bb_len: 20,
            bb_mult: 2.0,
            kc_len: 20,
            kc_mult: 1.5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AtrConfig {
    pub enabled: bool,
    pub period: usize,
}

impl Default for AtrConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            period: 14,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AdxConfig {
    pub enabled: bool,
    pub period: usize,
    pub smoothing: usize,
}

impl Default for AdxConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            period: 14,
            smoothing: 14,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CvdConfig {
    pub enabled: bool,
}

impl Default for CvdConfig {
    fn default() -> Self {
        Self { enabled: false }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum VrvpDisplayMode {
    #[default]
    UpDown,
    Total,
    Delta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum VrvpVolumeSource {
    #[default]
    Auto,
    Global,
    Native,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum VrvpRowsLayout {
    #[default]
    NumberOfRows,
    TicksPerRow,
}

fn default_vrvp_ticks_per_row() -> usize {
    10
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VrvpConfig {
    pub enabled: bool,
    #[serde(default)]
    pub rows_layout: VrvpRowsLayout,
    pub row_count: usize,
    #[serde(default = "default_vrvp_ticks_per_row")]
    pub ticks_per_row: usize,
    pub value_area_pct: f64,
    pub width_pct: f32,
    pub right_side: bool,
    pub mode: VrvpDisplayMode,
    pub volume_source: VrvpVolumeSource,
    pub show_poc: bool,
    pub show_value_area_lines: bool,
    pub show_labels: bool,
    pub opacity: f32,
    pub up_color: String,
    pub down_color: String,
    pub poc_color: String,
    pub va_color: String,
    /// Legacy migration flags preserved for backward-compatible workspace JSON.
    #[serde(default)]
    pub rows_v2: bool,
    #[serde(default)]
    pub rows_v3: bool,
    /// One-time migration from legacy forced 240-row default to TradingView's standard 24-row world-anchored profile.
    #[serde(default)]
    pub rows_v4: bool,
}

impl Default for VrvpConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            rows_layout: VrvpRowsLayout::NumberOfRows,
            row_count: 24,
            ticks_per_row: 10,
            value_area_pct: 70.0,
            width_pct: 24.0,
            right_side: true,
            mode: VrvpDisplayMode::UpDown,
            volume_source: VrvpVolumeSource::Auto,
            show_poc: true,
            show_value_area_lines: false,
            show_labels: true,
            opacity: 0.62,
            up_color: "#26A69A".into(),
            down_color: "#EF5350".into(),
            poc_color: "#EF4444".into(),
            va_color: "#C084FC".into(),
            rows_v2: true,
            rows_v3: true,
            rows_v4: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VmcConfig {
    pub enabled: bool,
    pub wt_channel_len: usize,
    pub wt_average_len: usize,
    pub wt_ma_len: usize,
    pub ob_level1: f64,
    pub ob_level2: f64,
    pub ob_level3: f64,
    pub os_level1: f64,
    pub os_level2: f64,
    pub os_level3: f64,
    pub show_wt: bool,
    pub show_vwap: bool,
    pub show_mfi: bool,
    pub show_mfi_bar: bool,
    pub mfi_period: usize,
    pub mfi_multiplier: f64,
    pub mfi_pos_y: f64,
    pub show_rsi: bool,
    pub rsi_len: usize,
    pub show_stoch: bool,
    pub stoch_rsi_len: usize,
    pub stoch_len: usize,
    pub stoch_smooth_k: usize,
    pub stoch_smooth_d: usize,
    pub show_wt_divs: bool,
    pub show_wt_add_divs: bool,
    pub show_wt_hidden_divs: bool,
    pub show_rsi_divs: bool,
    pub show_price_divs: bool,
    pub show_gold_buy: bool,
    pub wt_div_ob: f64,
    pub wt_div_os: f64,
    pub wt_div_ob_add: f64,
    pub wt_div_os_add: f64,
    pub rsi_div_ob: f64,
    pub rsi_div_os: f64,
}

impl Default for VmcConfig {
    /// Exact TradingView `VMC Cipher_B_Divergences` parity defaults.
    fn default() -> Self {
        Self {
            enabled: true,
            wt_channel_len: 9,
            wt_average_len: 12,
            wt_ma_len: 3,
            ob_level1: 53.0,
            ob_level2: 60.0,
            ob_level3: 100.0,
            os_level1: -53.0,
            os_level2: -60.0,
            os_level3: -75.0,
            show_wt: true,
            show_vwap: true,
            show_mfi: true,
            show_mfi_bar: true,
            mfi_period: 60,
            mfi_multiplier: 150.0,
            mfi_pos_y: 2.5,
            show_rsi: true,
            rsi_len: 14,
            show_stoch: true,
            stoch_rsi_len: 14,
            stoch_len: 14,
            stoch_smooth_k: 3,
            stoch_smooth_d: 3,
            show_wt_divs: true,
            show_wt_add_divs: true,
            show_wt_hidden_divs: false,
            show_rsi_divs: true,
            show_price_divs: false,
            show_gold_buy: true,
            wt_div_ob: 45.0,
            wt_div_os: -65.0,
            wt_div_ob_add: 15.0,
            wt_div_os_add: -40.0,
            rsi_div_ob: 60.0,
            rsi_div_os: 30.0,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_grid_opacity() -> f32 {
    0.85
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum GridMode {
    #[default]
    Both,
    Horizontal,
    Vertical,
    Off,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct IndicatorConfig {
    pub emas: Vec<EmaConfig>,
    pub smas: Vec<SmaConfig>,
    pub bollinger: BollingerConfig,
    pub vwap: VwapConfig,
    pub supertrend: SupertrendConfig,
    pub ichimoku: IchimokuConfig,
    pub psar: PsarConfig,
    pub keltner: KeltnerConfig,
    pub vrvp: VrvpConfig,
    pub vmc: VmcConfig,
    pub rsi_pane: RsiPaneConfig,
    pub macd: MacdConfig,
    pub stoch_rsi_pane: StochRsiPaneConfig,
    pub squeeze: SqueezeConfig,
    pub atr: AtrConfig,
    pub adx: AdxConfig,
    pub cvd: CvdConfig,
    pub show_volume_bars: bool,
    pub show_ema_axis_labels: bool,
    pub show_mark_line: bool,
    pub show_index_line: bool,
    #[serde(default = "default_true")]
    pub show_countdown: bool,
    #[serde(default)]
    pub grid_mode: GridMode,
    #[serde(default = "default_grid_opacity")]
    pub grid_opacity: f32,
    #[serde(default)]
    pub favorite_indicators: Vec<String>,
}

impl IndicatorConfig {
    pub fn active_oscillator_count(&self) -> usize {
        [
            self.vmc.enabled,
            self.rsi_pane.enabled,
            self.macd.enabled,
            self.stoch_rsi_pane.enabled,
            self.squeeze.enabled,
            self.atr.enabled,
            self.adx.enabled,
            self.cvd.enabled,
        ]
        .into_iter()
        .filter(|&x| x)
        .count()
    }
}

impl Default for IndicatorConfig {
    fn default() -> Self {
        Self {
            emas: vec![
                EmaConfig {
                    id: "ema-50".into(),
                    period: 50,
                    color: "#EF4444".into(),
                    line_width: 2.0,
                    source: PriceSource::Close,
                    visible: true,
                },
                EmaConfig {
                    id: "ema-200".into(),
                    period: 200,
                    color: "#FFFFFF".into(),
                    line_width: 2.0,
                    source: PriceSource::Close,
                    visible: true,
                },
            ],
            smas: Vec::new(),
            bollinger: BollingerConfig::default(),
            vwap: VwapConfig::default(),
            supertrend: SupertrendConfig::default(),
            ichimoku: IchimokuConfig::default(),
            psar: PsarConfig::default(),
            keltner: KeltnerConfig::default(),
            vrvp: VrvpConfig::default(),
            vmc: VmcConfig::default(),
            rsi_pane: RsiPaneConfig::default(),
            macd: MacdConfig::default(),
            stoch_rsi_pane: StochRsiPaneConfig::default(),
            squeeze: SqueezeConfig::default(),
            atr: AtrConfig::default(),
            adx: AdxConfig::default(),
            cvd: CvdConfig::default(),
            show_volume_bars: true,
            show_ema_axis_labels: true,
            show_mark_line: true,
            show_index_line: false,
            show_countdown: true,
            grid_mode: GridMode::Both,
            grid_opacity: 0.85,
            favorite_indicators: vec!["vrvp".into(), "vmc".into(), "ema".into()],
        }
    }
}
