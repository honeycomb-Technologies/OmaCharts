//! TradingView-grade Alarm Engine supporting:
//! - Price levels (crossing / crossing up / crossing down / greater than / less than)
//! - Drawing lines & shapes (Trendline, Ray, Extended, HLine, HRay, Channel Upper/Lower/Midline,
//!   Fib Retracement ratios, Rectangle Upper/Lower/Midline, Long/Short Entry/Target/Stop)
//! - Indicators (Price × EMA, EMA Fast × Slow Cross, VRVP POC/VAH/VAL, VMC Cipher B Signals &
//!   Divergences, VMC Oscillators, VMC Stoch %K/%D Cross, RSI Threshold, Supertrend Flip)
//! - Deterministic tick + bar-close evaluation with frequency gating & non-retroactive seeding
//! - Synthesized PCM WAV audio chimes + native desktop notification + Discord/Slack/JSON webhook

use crate::db::{AlertCondition, PriceAlert};
use crate::drawings::{Drawing, DrawingGeometry};
use crate::indicators::extras::{SupertrendResult, compute_rsi_pane, compute_supertrend};
use crate::indicators::math::compute_ema_series;
use crate::indicators::vmc::{DivKind, DivSource, VmcBar, VmcResult, VmcSignalKind, compute_vmc_cipher_b};
use crate::indicators::vrvp::{VolumeProfileResult, compute_volume_profile_with_layout};
use crate::indicators::{EmaConfig, IndicatorConfig, PriceSource};
use crate::types::{Candle, format_price};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum AlertCrossingCondition {
    #[default]
    Crossing,
    CrossingUp,
    CrossingDown,
    GreaterThan,
    LessThan,
}

impl AlertCrossingCondition {
    pub const ALL: &'static [Self] = &[
        Self::Crossing,
        Self::CrossingUp,
        Self::CrossingDown,
        Self::GreaterThan,
        Self::LessThan,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Crossing => "Crossing",
            Self::CrossingUp => "Crossing Up",
            Self::CrossingDown => "Crossing Down",
            Self::GreaterThan => "Greater Than",
            Self::LessThan => "Less Than",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Crossing => "Cross",
            Self::CrossingUp => "Cross ↑",
            Self::CrossingDown => "Cross ↓",
            Self::GreaterThan => "Above",
            Self::LessThan => "Below",
        }
    }

    pub fn from_legacy(c: AlertCondition) -> Self {
        match c {
            AlertCondition::Above => Self::CrossingUp,
            AlertCondition::Below => Self::CrossingDown,
            AlertCondition::Cross => Self::Crossing,
        }
    }

    pub fn to_legacy(self) -> AlertCondition {
        match self {
            Self::CrossingUp | Self::GreaterThan => AlertCondition::Above,
            Self::CrossingDown | Self::LessThan => AlertCondition::Below,
            Self::Crossing => AlertCondition::Cross,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum AlertFrequency {
    #[default]
    Once,
    OncePerBar,
    OncePerBarClose,
    EveryTime,
}

impl AlertFrequency {
    pub const ALL: &'static [Self] = &[
        Self::Once,
        Self::OncePerBar,
        Self::OncePerBarClose,
        Self::EveryTime,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Once => "Only Once",
            Self::OncePerBar => "Once Per Bar",
            Self::OncePerBarClose => "Once Per Bar Close",
            Self::EveryTime => "Every Time",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Once => "Once",
            Self::OncePerBar => "1/Bar",
            Self::OncePerBarClose => "Bar Close",
            Self::EveryTime => "Every",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum AlertStatus {
    #[default]
    Active,
    Paused,
    Triggered,
    Expired,
}

impl AlertStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Paused => "Paused",
            Self::Triggered => "Triggered",
            Self::Expired => "Expired",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum AlertSoundKind {
    #[default]
    Chime,
    Bell,
    Ping,
    Urgent,
    None,
}

impl AlertSoundKind {
    pub const ALL: &'static [Self] = &[
        Self::Chime,
        Self::Bell,
        Self::Ping,
        Self::Urgent,
        Self::None,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Chime => "Chime",
            Self::Bell => "Bell",
            Self::Ping => "Ping",
            Self::Urgent => "Urgent",
            Self::None => "Mute",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum DrawingAlertSubTarget {
    #[default]
    Line,
    Upper,
    Lower,
    Midline,
    Entry,
    Target,
    Stop,
    FibLevel,
}

impl DrawingAlertSubTarget {
    pub fn label(self) -> &'static str {
        match self {
            Self::Line => "Line",
            Self::Upper => "Upper",
            Self::Lower => "Lower",
            Self::Midline => "Midline",
            Self::Entry => "Entry",
            Self::Target => "Target",
            Self::Stop => "Stop",
            Self::FibLevel => "Fib Level",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum VrvpAlertLevel {
    #[default]
    Poc,
    Vah,
    Val,
}

impl VrvpAlertLevel {
    pub const ALL: &'static [Self] = &[Self::Poc, Self::Vah, Self::Val];

    pub fn label(self) -> &'static str {
        match self {
            Self::Poc => "POC",
            Self::Vah => "VAH",
            Self::Val => "VAL",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum VmcSignalAlertKind {
    #[default]
    BigBuy,
    BigSell,
    WtBullCross,
    WtBearCross,
    GoldBuy,
    WtBullDiv,
    WtBearDiv,
    WtHiddenBullDiv,
    WtHiddenBearDiv,
    RsiBullDiv,
    RsiBearDiv,
}

impl VmcSignalAlertKind {
    pub const ALL: &'static [Self] = &[
        Self::BigBuy,
        Self::BigSell,
        Self::WtBullCross,
        Self::WtBearCross,
        Self::GoldBuy,
        Self::WtBullDiv,
        Self::WtBearDiv,
        Self::WtHiddenBullDiv,
        Self::WtHiddenBearDiv,
        Self::RsiBullDiv,
        Self::RsiBearDiv,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::BigBuy => "Big Buy Green Dot",
            Self::BigSell => "Big Sell Red Dot",
            Self::WtBullCross => "WT Bull Cross",
            Self::WtBearCross => "WT Bear Cross",
            Self::GoldBuy => "Gold Buy Circle",
            Self::WtBullDiv => "WT Bull Divergence",
            Self::WtBearDiv => "WT Bear Divergence",
            Self::WtHiddenBullDiv => "WT Hidden Bull Div",
            Self::WtHiddenBearDiv => "WT Hidden Bear Div",
            Self::RsiBullDiv => "RSI Bull Divergence",
            Self::RsiBearDiv => "RSI Bear Divergence",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum VmcOscMetric {
    #[default]
    Wt1,
    Wt2,
    WtVwap,
    RsiMfi,
    Rsi,
    StochK,
    StochD,
}

impl VmcOscMetric {
    pub const ALL: &'static [Self] = &[
        Self::Wt1,
        Self::Wt2,
        Self::WtVwap,
        Self::RsiMfi,
        Self::Rsi,
        Self::StochK,
        Self::StochD,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Wt1 => "WaveTrend WT1",
            Self::Wt2 => "WaveTrend WT2",
            Self::WtVwap => "WT VWAP",
            Self::RsiMfi => "Money Flow (MFI)",
            Self::Rsi => "Wilder RSI",
            Self::StochK => "Stoch %K",
            Self::StochD => "Stoch %D",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum AlertTarget {
    Price {
        price: f64,
        #[serde(default)]
        condition: AlertCrossingCondition,
    },
    Drawing {
        drawing_id: String,
        #[serde(default)]
        drawing_kind: String,
        #[serde(default)]
        sub_target: DrawingAlertSubTarget,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fib_ratio: Option<f64>,
        #[serde(default)]
        condition: AlertCrossingCondition,
    },
    EmaPrice {
        #[serde(default)]
        ema_id: String,
        period: usize,
        #[serde(default)]
        source: PriceSource,
        #[serde(default)]
        condition: AlertCrossingCondition,
    },
    EmaCross {
        #[serde(default)]
        fast_ema_id: String,
        fast_period: usize,
        #[serde(default)]
        slow_ema_id: String,
        slow_period: usize,
        #[serde(default)]
        condition: AlertCrossingCondition,
    },
    Vrvp {
        #[serde(default)]
        level: VrvpAlertLevel,
        #[serde(default)]
        condition: AlertCrossingCondition,
    },
    VmcSignal {
        #[serde(default)]
        signal: VmcSignalAlertKind,
    },
    VmcOsc {
        #[serde(default)]
        metric: VmcOscMetric,
        #[serde(default)]
        condition: AlertCrossingCondition,
        threshold: f64,
    },
    VmcStochCross {
        #[serde(default)]
        condition: AlertCrossingCondition,
    },
    RsiThreshold {
        #[serde(default = "default_rsi_period")]
        period: usize,
        #[serde(default)]
        condition: AlertCrossingCondition,
        threshold: f64,
    },
    SupertrendFlip {
        /// None = either flip, Some(true) = flip bullish, Some(false) = flip bearish
        #[serde(default)]
        bullish_only: Option<bool>,
    },
}

fn default_rsi_period() -> usize {
    14
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertTriggerLog {
    pub id: String,
    pub alert_id: String,
    pub market_key: String,
    pub timeframe: String,
    pub alert_name: String,
    pub message: String,
    pub trigger_price: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_value: Option<f64>,
    pub triggered_at: i64,
    pub bar_time: i64,
    #[serde(default)]
    pub read: bool,
}

pub fn is_alertable_drawing(drawing: &Drawing) -> bool {
    matches!(
        drawing.geometry,
        DrawingGeometry::Trendline { .. }
            | DrawingGeometry::Ray { .. }
            | DrawingGeometry::Extended { .. }
            | DrawingGeometry::HLine { .. }
            | DrawingGeometry::HRay { .. }
            | DrawingGeometry::Channel { .. }
            | DrawingGeometry::Fib { .. }
            | DrawingGeometry::Rect { .. }
            | DrawingGeometry::LongPos { .. }
            | DrawingGeometry::ShortPos { .. }
    )
}

pub fn drawing_kind_slug(g: &DrawingGeometry) -> &'static str {
    match g {
        DrawingGeometry::Trendline { .. } => "trendline",
        DrawingGeometry::Ray { .. } => "ray",
        DrawingGeometry::Extended { .. } => "extended",
        DrawingGeometry::HLine { .. } => "h-line",
        DrawingGeometry::HRay { .. } => "h-ray",
        DrawingGeometry::VLine { .. } => "v-line",
        DrawingGeometry::Channel { .. } => "channel",
        DrawingGeometry::Fib { .. } => "fib",
        DrawingGeometry::Rect { .. } => "rect",
        DrawingGeometry::LongPos { .. } => "long-pos",
        DrawingGeometry::ShortPos { .. } => "short-pos",
        DrawingGeometry::Frvp { .. } => "frvp",
        DrawingGeometry::Measure { .. } => "measure",
        DrawingGeometry::Brush { .. } => "brush",
        DrawingGeometry::Text { .. } => "text",
    }
}

pub fn sub_targets_for_drawing(g: &DrawingGeometry) -> &'static [DrawingAlertSubTarget] {
    match g {
        DrawingGeometry::Channel { .. } | DrawingGeometry::Rect { .. } => &[
            DrawingAlertSubTarget::Upper,
            DrawingAlertSubTarget::Lower,
            DrawingAlertSubTarget::Midline,
        ],
        DrawingGeometry::LongPos { .. } | DrawingGeometry::ShortPos { .. } => &[
            DrawingAlertSubTarget::Target,
            DrawingAlertSubTarget::Stop,
            DrawingAlertSubTarget::Entry,
        ],
        DrawingGeometry::Fib { .. } => &[DrawingAlertSubTarget::FibLevel],
        _ => &[DrawingAlertSubTarget::Line],
    }
}

pub fn default_sub_target_for_drawing(g: &DrawingGeometry) -> DrawingAlertSubTarget {
    sub_targets_for_drawing(g)
        .first()
        .copied()
        .unwrap_or(DrawingAlertSubTarget::Line)
}

pub fn is_indicator_target(target: &AlertTarget) -> bool {
    matches!(
        target,
        AlertTarget::EmaPrice { .. }
            | AlertTarget::EmaCross { .. }
            | AlertTarget::Vrvp { .. }
            | AlertTarget::VmcSignal { .. }
            | AlertTarget::VmcOsc { .. }
            | AlertTarget::VmcStochCross { .. }
            | AlertTarget::RsiThreshold { .. }
            | AlertTarget::SupertrendFlip { .. }
    )
}

pub fn format_target_summary(target: &AlertTarget, decimals: u8) -> String {
    match target {
        AlertTarget::Price { price, condition } => {
            format!("Price {} {}", condition.label(), format_price(*price, decimals))
        }
        AlertTarget::Drawing {
            drawing_kind,
            sub_target,
            fib_ratio,
            condition,
            ..
        } => {
            let sub = match sub_target {
                DrawingAlertSubTarget::FibLevel => {
                    format!("Fib {:.3}", fib_ratio.unwrap_or(0.618))
                }
                DrawingAlertSubTarget::Line => drawing_kind.to_uppercase(),
                other => format!("{} ({})", drawing_kind.to_uppercase(), other.label()),
            };
            format!("{sub} {}", condition.label())
        }
        AlertTarget::EmaPrice {
            period, condition, ..
        } => format!("Price {} EMA {period}", condition.label()),
        AlertTarget::EmaCross {
            fast_period,
            slow_period,
            condition,
            ..
        } => format!("EMA {fast_period} {} EMA {slow_period}", condition.label()),
        AlertTarget::Vrvp { level, condition } => {
            format!("Price {} VRVP {}", condition.label(), level.label())
        }
        AlertTarget::VmcSignal { signal } => format!("VMC: {}", signal.label()),
        AlertTarget::VmcOsc {
            metric,
            condition,
            threshold,
        } => format!("{} {} {:.1}", metric.label(), condition.label(), threshold),
        AlertTarget::VmcStochCross { condition } => {
            format!("Stoch %K {} %D", condition.label())
        }
        AlertTarget::RsiThreshold {
            period,
            condition,
            threshold,
        } => format!("RSI({period}) {} {:.1}", condition.label(), threshold),
        AlertTarget::SupertrendFlip { bullish_only } => match bullish_only {
            Some(true) => "Supertrend Flip Bullish".to_string(),
            Some(false) => "Supertrend Flip Bearish".to_string(),
            None => "Supertrend Flip (Any)".to_string(),
        },
    }
}

/// Computes the exact live price of any alertable drawing line/level at Unix timestamp `time_sec`.
/// Handles sloped Trendlines (respecting `extend_left`/`extend_right`), Rays, Extended Lines,
/// Parallel Channels (Upper/Lower/Midline), Fib ratios, Rectangles, HLine/HRay, and Long/Short R:R boxes.
pub fn resolve_drawing_target_price(
    drawing: &Drawing,
    sub_target: DrawingAlertSubTarget,
    time_sec: i64,
    fib_ratio: Option<f64>,
) -> Option<f64> {
    match &drawing.geometry {
        DrawingGeometry::HLine { price } => price.is_finite().then_some(*price),
        DrawingGeometry::HRay { p1 } => {
            if time_sec < p1.time || !p1.price.is_finite() {
                None
            } else {
                Some(p1.price)
            }
        }
        DrawingGeometry::Trendline {
            p1,
            p2,
            extend_left,
            extend_right,
        } => {
            let dt = (p2.time - p1.time) as f64;
            if dt.abs() < 1e-6 {
                return ((time_sec - p1.time).abs() <= 1).then_some((p1.price + p2.price) * 0.5);
            }
            let min_t = p1.time.min(p2.time);
            let max_t = p1.time.max(p2.time);
            if !extend_left && time_sec < min_t {
                return None;
            }
            if !extend_right && time_sec > max_t {
                return None;
            }
            let slope = (p2.price - p1.price) / dt;
            let v = p1.price + slope * (time_sec - p1.time) as f64;
            v.is_finite().then_some(v)
        }
        DrawingGeometry::Ray { p1, p2 } => {
            let dt = (p2.time - p1.time) as f64;
            if dt.abs() < 1e-6 {
                return None;
            }
            if dt > 0.0 && time_sec < p1.time {
                return None;
            }
            if dt < 0.0 && time_sec > p1.time {
                return None;
            }
            let slope = (p2.price - p1.price) / dt;
            let v = p1.price + slope * (time_sec - p1.time) as f64;
            v.is_finite().then_some(v)
        }
        DrawingGeometry::Extended { p1, p2 } => {
            let dt = (p2.time - p1.time) as f64;
            if dt.abs() < 1e-6 {
                return None;
            }
            let slope = (p2.price - p1.price) / dt;
            let v = p1.price + slope * (time_sec - p1.time) as f64;
            v.is_finite().then_some(v)
        }
        DrawingGeometry::Channel { p1, p2, p3, .. } => {
            let dt = (p2.time - p1.time) as f64;
            if dt.abs() < 1e-6 || time_sec < p1.time.min(p2.time) {
                return None;
            }
            let slope = (p2.price - p1.price) / dt;
            let base_t = p1.price + slope * (time_sec - p1.time) as f64;
            let base_p3 = p1.price + slope * (p3.time - p1.time) as f64;
            let offset = p3.price - base_p3;
            let upper = base_t.max(base_t + offset);
            let lower = base_t.min(base_t + offset);
            let v = match sub_target {
                DrawingAlertSubTarget::Upper => upper,
                DrawingAlertSubTarget::Lower => lower,
                DrawingAlertSubTarget::Midline => (upper + lower) * 0.5,
                _ => upper,
            };
            v.is_finite().then_some(v)
        }
        DrawingGeometry::Fib { p1, p2, .. } => {
            let ratio = fib_ratio.unwrap_or(0.618);
            let v = p2.price + (p1.price - p2.price) * ratio;
            v.is_finite().then_some(v)
        }
        DrawingGeometry::Rect { p1, p2, .. } => {
            let upper = p1.price.max(p2.price);
            let lower = p1.price.min(p2.price);
            let v = match sub_target {
                DrawingAlertSubTarget::Upper => upper,
                DrawingAlertSubTarget::Lower => lower,
                DrawingAlertSubTarget::Midline => (upper + lower) * 0.5,
                _ => upper,
            };
            v.is_finite().then_some(v)
        }
        DrawingGeometry::LongPos {
            entry,
            stop_price,
            target_price,
            ..
        }
        | DrawingGeometry::ShortPos {
            entry,
            stop_price,
            target_price,
            ..
        } => {
            let v = match sub_target {
                DrawingAlertSubTarget::Entry => entry.price,
                DrawingAlertSubTarget::Stop => *stop_price,
                DrawingAlertSubTarget::Target => *target_price,
                _ => *target_price,
            };
            v.is_finite().then_some(v)
        }
        _ => None,
    }
}

pub fn check_crossing_condition(
    condition: AlertCrossingCondition,
    prev_val: Option<f64>,
    prev_ref: Option<f64>,
    curr_val: f64,
    curr_ref: f64,
) -> bool {
    if !curr_val.is_finite() || !curr_ref.is_finite() {
        return false;
    }
    let curr_diff = curr_val - curr_ref;
    match condition {
        AlertCrossingCondition::GreaterThan => return curr_diff > 0.0,
        AlertCrossingCondition::LessThan => return curr_diff < 0.0,
        _ => {}
    }
    let (Some(pv), Some(pr)) = (prev_val, prev_ref) else {
        return false;
    };
    if !pv.is_finite() || !pr.is_finite() {
        return false;
    }
    let prev_diff = pv - pr;
    let crossed_up = prev_diff <= 0.0 && curr_diff > 0.0;
    let crossed_down = prev_diff >= 0.0 && curr_diff < 0.0;
    match condition {
        AlertCrossingCondition::CrossingUp => crossed_up,
        AlertCrossingCondition::CrossingDown => crossed_down,
        AlertCrossingCondition::Crossing => crossed_up || crossed_down,
        AlertCrossingCondition::GreaterThan | AlertCrossingCondition::LessThan => false,
    }
}

#[derive(Debug, Clone)]
pub struct AlertRuntimeEntry {
    pub seeded: bool,
    pub prev_val: Option<f64>,
    pub prev_ref: Option<f64>,
    pub last_observed_bar_time: Option<i64>,
    pub seen_signal_keys: HashSet<String>,
    pub config_key: String,
}

pub type AlertRuntimeMap = HashMap<String, AlertRuntimeEntry>;

pub struct AlertEvalContext<'a> {
    pub market_key: &'a str,
    pub timeframe: Option<&'a str>,
    pub live_price: f64,
    pub now_sec: i64,
    pub price_decimals: u8,
    pub candles: &'a [Candle],
    pub drawings: &'a [Drawing],
    pub indicators: &'a IndicatorConfig,
    pub vmc_result: Option<&'a VmcResult>,
    pub vrvp_profile: Option<&'a VolumeProfileResult>,
    pub ema_series: &'a [(EmaConfig, Vec<Option<f64>>)],
    pub supertrend: Option<&'a SupertrendResult>,
}

#[derive(Debug, Clone)]
pub struct AlertTriggerEvent {
    pub alert_id: String,
    pub next_status: AlertStatus,
    pub trigger_price: f64,
    pub reference_value: Option<f64>,
    pub bar_time: i64,
    pub log: AlertTriggerLog,
}

fn read_vmc_metric(bar: &VmcBar, metric: VmcOscMetric) -> Option<f64> {
    match metric {
        VmcOscMetric::Wt1 => bar.wt1,
        VmcOscMetric::Wt2 => bar.wt2,
        VmcOscMetric::WtVwap => bar.wt_vwap,
        VmcOscMetric::RsiMfi => bar.rsi_mfi,
        VmcOscMetric::Rsi => bar.rsi,
        VmcOscMetric::StochK => bar.stoch_k,
        VmcOscMetric::StochD => bar.stoch_d,
    }
}

fn find_matching_vmc_signal(
    vmc: &VmcResult,
    signal: VmcSignalAlertKind,
    eval_idx: usize,
) -> Option<(String, Option<f64>)> {
    for s in vmc.signals.iter().rev() {
        if s.index < eval_idx {
            break;
        }
        if s.index != eval_idx {
            continue;
        }
        let matched = matches!(
            (signal, s.kind),
            (VmcSignalAlertKind::WtBullCross, VmcSignalKind::SmallBull | VmcSignalKind::BigBuy)
                | (VmcSignalAlertKind::WtBearCross, VmcSignalKind::SmallBear | VmcSignalKind::BigSell)
                | (VmcSignalAlertKind::BigBuy, VmcSignalKind::BigBuy)
                | (VmcSignalAlertKind::BigSell, VmcSignalKind::BigSell)
                | (VmcSignalAlertKind::GoldBuy, VmcSignalKind::GoldBuy)
        );
        if matched {
            return Some((format!("{:?}@{}", s.kind, s.time), Some(s.wt2)));
        }
    }

    if eval_idx >= 4 {
        let confirmed_end = eval_idx - 2;
        for d in vmc.divergences.iter().rev() {
            if d.end_index != confirmed_end {
                continue;
            }
            let matched = matches!(
                (signal, d.source, d.kind),
                (VmcSignalAlertKind::WtBullDiv, DivSource::Wt, DivKind::Bull)
                    | (VmcSignalAlertKind::WtBearDiv, DivSource::Wt, DivKind::Bear)
                    | (VmcSignalAlertKind::WtHiddenBullDiv, DivSource::Wt, DivKind::HiddenBull)
                    | (VmcSignalAlertKind::WtHiddenBearDiv, DivSource::Wt, DivKind::HiddenBear)
                    | (VmcSignalAlertKind::RsiBullDiv, DivSource::Rsi, DivKind::Bull)
                    | (VmcSignalAlertKind::RsiBearDiv, DivSource::Rsi, DivKind::Bear)
            );
            if matched {
                return Some((
                    format!("div:{:?}:{:?}:{}", d.source, d.kind, d.end_time),
                    Some(d.end_osc),
                ));
            }
        }
    }
    None
}

fn ema_at(
    candles: &[Candle],
    ema_id: &str,
    period: usize,
    source: PriceSource,
    bar_idx: usize,
    ema_series: &[(EmaConfig, Vec<Option<f64>>)],
) -> Option<f64> {
    if bar_idx >= candles.len() {
        return None;
    }
    if let Some((_, vals)) = ema_series
        .iter()
        .find(|(c, _)| (!ema_id.is_empty() && c.id == ema_id) || c.period == period)
    {
        if let Some(v) = vals.get(bar_idx).copied().flatten() {
            return Some(v);
        }
    }
    let cfg = EmaConfig {
        id: ema_id.to_string(),
        period: period.max(1),
        color: "#EF4444".into(),
        line_width: 2.0,
        source,
        visible: true,
    };
    let series = compute_ema_series(candles, &cfg);
    series.get(bar_idx).copied().flatten()
}

/// Evaluates all active alerts for the given market context and returns newly triggered alerts.
/// Safe to invoke on every WebSocket tick, candle update, or mobile refresh cycle.
pub fn evaluate_alerts_for_context(
    alerts: &[PriceAlert],
    ctx: &AlertEvalContext<'_>,
    runtime: &mut AlertRuntimeMap,
) -> Vec<AlertTriggerEvent> {
    let mut triggers = Vec::new();
    let has_candles = ctx.candles.len() >= 2;
    let latest_candle = ctx.candles.last();
    let latest_bar_time = latest_candle
        .map(|c| c.time)
        .unwrap_or_else(|| (ctx.now_sec / 60) * 60);

    let mut owned_vmc: Option<VmcResult> = None;
    let mut owned_vrvp: Option<VolumeProfileResult> = None;
    let mut owned_st: Option<SupertrendResult> = None;

    for alert in alerts {
        if alert.deleted || !alert.enabled || alert.effective_status() != AlertStatus::Active {
            continue;
        }
        if alert.market_key != ctx.market_key {
            continue;
        }

        let target = alert.effective_target();
        let needs_candles =
            is_indicator_target(&target) || alert.frequency == AlertFrequency::OncePerBarClose;
        if needs_candles {
            if !has_candles {
                continue;
            }
            if let Some(tf) = ctx.timeframe
                && !alert.timeframe.is_empty()
                && alert.timeframe != tf
            {
                continue;
            }
        }

        let cfg_key = serde_json::to_string(&(&alert.market_key, &alert.timeframe, &target, alert.frequency))
            .unwrap_or_default();
        let rt = runtime
            .entry(alert.id.clone())
            .or_insert_with(|| AlertRuntimeEntry {
                seeded: false,
                prev_val: None,
                prev_ref: None,
                last_observed_bar_time: Some(latest_bar_time),
                seen_signal_keys: HashSet::new(),
                config_key: cfg_key.clone(),
            });
        if rt.config_key != cfg_key {
            rt.seeded = false;
            rt.prev_val = None;
            rt.prev_ref = None;
            rt.last_observed_bar_time = Some(latest_bar_time);
            rt.seen_signal_keys.clear();
            rt.config_key = cfg_key;
        }

        let mut eval_idx = ctx.candles.len().saturating_sub(1);
        let mut eval_bar_time = latest_bar_time;
        let mut eval_price = ctx.live_price;

        if alert.frequency == AlertFrequency::OncePerBarClose {
            let Some(last_c) = latest_candle else { continue };
            if !rt.seeded {
                rt.seeded = true;
                rt.last_observed_bar_time = Some(last_c.time);
                if let AlertTarget::VmcSignal { signal } = target {
                    let vmc_ref = if let Some(v) = ctx.vmc_result {
                        v
                    } else {
                        owned_vmc.get_or_insert_with(|| {
                            compute_vmc_cipher_b(ctx.candles, &ctx.indicators.vmc)
                        })
                    };
                    if let Some((k, _)) =
                        find_matching_vmc_signal(vmc_ref, signal, ctx.candles.len().saturating_sub(2))
                    {
                        rt.seen_signal_keys.insert(k);
                    }
                }
                continue;
            }
            if rt.last_observed_bar_time.is_some_and(|t| last_c.time <= t) {
                continue;
            }
            rt.last_observed_bar_time = Some(last_c.time);
            if ctx.candles.len() < 3 {
                continue;
            }
            eval_idx = ctx.candles.len() - 2;
            let closed = &ctx.candles[eval_idx];
            eval_bar_time = closed.time;
            eval_price = closed.close;
        } else {
            rt.last_observed_bar_time = Some(latest_bar_time);
        }

        let blocked = match alert.frequency {
            AlertFrequency::OncePerBar | AlertFrequency::OncePerBarClose => {
                alert.last_trigger_bar_time == Some(eval_bar_time)
            }
            AlertFrequency::EveryTime => alert
                .triggered_at
                .is_some_and(|last_t| (ctx.now_sec - last_t) < alert.cooldown_sec.max(1)),
            AlertFrequency::Once => false,
        };

        let mut fired = false;
        let mut ref_val: Option<f64> = None;
        let mut next_val: Option<f64> = None;
        let mut next_ref: Option<f64> = None;

        match &target {
            AlertTarget::Price { price, condition } => {
                next_val = Some(eval_price);
                next_ref = Some(*price);
                ref_val = Some(*price);
                if alert.frequency == AlertFrequency::OncePerBarClose && has_candles && eval_idx >= 1 {
                    fired = check_crossing_condition(
                        *condition,
                        Some(ctx.candles[eval_idx - 1].close),
                        Some(*price),
                        eval_price,
                        *price,
                    );
                } else if rt.seeded
                    || matches!(
                        condition,
                        AlertCrossingCondition::GreaterThan | AlertCrossingCondition::LessThan
                    )
                {
                    fired = check_crossing_condition(
                        *condition,
                        rt.prev_val,
                        rt.prev_ref,
                        eval_price,
                        *price,
                    );
                }
            }
            AlertTarget::Drawing {
                drawing_id,
                sub_target,
                fib_ratio,
                condition,
                ..
            } => {
                let Some(drw) = ctx
                    .drawings
                    .iter()
                    .find(|d| d.id == *drawing_id && !d.deleted)
                else {
                    rt.seeded = true;
                    rt.prev_val = Some(eval_price);
                    rt.prev_ref = None;
                    continue;
                };
                let eval_t = if alert.frequency == AlertFrequency::OncePerBarClose {
                    eval_bar_time
                } else {
                    ctx.now_sec
                };
                let Some(line_p) = resolve_drawing_target_price(drw, *sub_target, eval_t, *fib_ratio)
                else {
                    rt.seeded = true;
                    rt.prev_val = Some(eval_price);
                    rt.prev_ref = None;
                    continue;
                };
                next_val = Some(eval_price);
                next_ref = Some(line_p);
                ref_val = Some(line_p);
                if alert.frequency == AlertFrequency::OncePerBarClose && has_candles && eval_idx >= 1 {
                    let prev_line = resolve_drawing_target_price(
                        drw,
                        *sub_target,
                        ctx.candles[eval_idx - 1].time,
                        *fib_ratio,
                    );
                    fired = check_crossing_condition(
                        *condition,
                        Some(ctx.candles[eval_idx - 1].close),
                        prev_line,
                        eval_price,
                        line_p,
                    );
                } else if rt.seeded
                    || matches!(
                        condition,
                        AlertCrossingCondition::GreaterThan | AlertCrossingCondition::LessThan
                    )
                {
                    fired = check_crossing_condition(
                        *condition,
                        rt.prev_val,
                        rt.prev_ref,
                        eval_price,
                        line_p,
                    );
                }
            }
            AlertTarget::EmaPrice {
                ema_id,
                period,
                source,
                condition,
            } => {
                let Some(curr_ema) =
                    ema_at(ctx.candles, ema_id, *period, *source, eval_idx, ctx.ema_series)
                else {
                    continue;
                };
                next_val = Some(eval_price);
                next_ref = Some(curr_ema);
                ref_val = Some(curr_ema);
                if alert.frequency == AlertFrequency::OncePerBarClose && eval_idx >= 1 {
                    let prev_ema = ema_at(
                        ctx.candles,
                        ema_id,
                        *period,
                        *source,
                        eval_idx - 1,
                        ctx.ema_series,
                    );
                    fired = check_crossing_condition(
                        *condition,
                        Some(ctx.candles[eval_idx - 1].close),
                        prev_ema,
                        eval_price,
                        curr_ema,
                    );
                } else if rt.seeded
                    || matches!(
                        condition,
                        AlertCrossingCondition::GreaterThan | AlertCrossingCondition::LessThan
                    )
                {
                    fired = check_crossing_condition(
                        *condition,
                        rt.prev_val,
                        rt.prev_ref,
                        eval_price,
                        curr_ema,
                    );
                }
            }
            AlertTarget::EmaCross {
                fast_ema_id,
                fast_period,
                slow_ema_id,
                slow_period,
                condition,
            } => {
                let Some(curr_fast) = ema_at(
                    ctx.candles,
                    fast_ema_id,
                    *fast_period,
                    PriceSource::Close,
                    eval_idx,
                    ctx.ema_series,
                ) else {
                    continue;
                };
                let Some(curr_slow) = ema_at(
                    ctx.candles,
                    slow_ema_id,
                    *slow_period,
                    PriceSource::Close,
                    eval_idx,
                    ctx.ema_series,
                ) else {
                    continue;
                };
                next_val = Some(curr_fast);
                next_ref = Some(curr_slow);
                ref_val = Some(curr_slow);
                if alert.frequency == AlertFrequency::OncePerBarClose && eval_idx >= 1 {
                    let pf = ema_at(
                        ctx.candles,
                        fast_ema_id,
                        *fast_period,
                        PriceSource::Close,
                        eval_idx - 1,
                        ctx.ema_series,
                    );
                    let ps = ema_at(
                        ctx.candles,
                        slow_ema_id,
                        *slow_period,
                        PriceSource::Close,
                        eval_idx - 1,
                        ctx.ema_series,
                    );
                    fired = check_crossing_condition(*condition, pf, ps, curr_fast, curr_slow);
                } else if rt.seeded {
                    fired = check_crossing_condition(
                        *condition,
                        rt.prev_val,
                        rt.prev_ref,
                        curr_fast,
                        curr_slow,
                    );
                }
            }
            AlertTarget::Vrvp { level, condition } => {
                let vp_opt = if let Some(v) = ctx.vrvp_profile {
                    Some(v)
                } else {
                    if owned_vrvp.is_none() {
                        let from = ctx.candles.len().saturating_sub(180);
                        let to = ctx.candles.len().saturating_sub(1);
                        owned_vrvp = compute_volume_profile_with_layout(
                            ctx.candles,
                            from,
                            to,
                            ctx.indicators.vrvp.rows_layout,
                            ctx.indicators.vrvp.row_count,
                            ctx.indicators.vrvp.ticks_per_row,
                            ctx.indicators.vrvp.value_area_pct,
                            ctx.indicators.vrvp.volume_source,
                            0.0,
                        );
                    }
                    owned_vrvp.as_ref()
                };
                let Some(vp) = vp_opt else { continue };
                let level_p = match level {
                    VrvpAlertLevel::Poc => vp.poc_price,
                    VrvpAlertLevel::Vah => vp.vah_price,
                    VrvpAlertLevel::Val => vp.val_price,
                };
                next_val = Some(eval_price);
                next_ref = Some(level_p);
                ref_val = Some(level_p);
                if alert.frequency == AlertFrequency::OncePerBarClose && eval_idx >= 1 {
                    fired = check_crossing_condition(
                        *condition,
                        Some(ctx.candles[eval_idx - 1].close),
                        Some(level_p),
                        eval_price,
                        level_p,
                    );
                } else if rt.seeded
                    || matches!(
                        condition,
                        AlertCrossingCondition::GreaterThan | AlertCrossingCondition::LessThan
                    )
                {
                    fired = check_crossing_condition(
                        *condition,
                        rt.prev_val,
                        rt.prev_ref,
                        eval_price,
                        level_p,
                    );
                }
            }
            AlertTarget::VmcSignal { signal } => {
                let vmc_ref = if let Some(v) = ctx.vmc_result {
                    v
                } else {
                    owned_vmc
                        .get_or_insert_with(|| compute_vmc_cipher_b(ctx.candles, &ctx.indicators.vmc))
                };
                let matched = find_matching_vmc_signal(vmc_ref, *signal, eval_idx);
                if !rt.seeded {
                    if let Some((k, _)) = matched {
                        rt.seen_signal_keys.insert(k);
                    }
                    rt.seeded = true;
                    continue;
                }
                if let Some((k, v)) = matched
                    && !rt.seen_signal_keys.contains(&k)
                {
                    rt.seen_signal_keys.insert(k);
                    fired = true;
                    ref_val = v;
                }
            }
            AlertTarget::VmcOsc {
                metric,
                condition,
                threshold,
            } => {
                let vmc_ref = if let Some(v) = ctx.vmc_result {
                    v
                } else {
                    owned_vmc
                        .get_or_insert_with(|| compute_vmc_cipher_b(ctx.candles, &ctx.indicators.vmc))
                };
                let Some(curr_v) = vmc_ref
                    .bars
                    .get(eval_idx)
                    .and_then(|b| read_vmc_metric(b, *metric))
                else {
                    continue;
                };
                next_val = Some(curr_v);
                next_ref = Some(*threshold);
                ref_val = Some(curr_v);
                if alert.frequency == AlertFrequency::OncePerBarClose && eval_idx >= 1 {
                    let prev_v = vmc_ref
                        .bars
                        .get(eval_idx - 1)
                        .and_then(|b| read_vmc_metric(b, *metric));
                    fired = check_crossing_condition(
                        *condition,
                        prev_v,
                        Some(*threshold),
                        curr_v,
                        *threshold,
                    );
                } else if rt.seeded
                    || matches!(
                        condition,
                        AlertCrossingCondition::GreaterThan | AlertCrossingCondition::LessThan
                    )
                {
                    fired = check_crossing_condition(
                        *condition,
                        rt.prev_val,
                        rt.prev_ref,
                        curr_v,
                        *threshold,
                    );
                }
            }
            AlertTarget::VmcStochCross { condition } => {
                let vmc_ref = if let Some(v) = ctx.vmc_result {
                    v
                } else {
                    owned_vmc
                        .get_or_insert_with(|| compute_vmc_cipher_b(ctx.candles, &ctx.indicators.vmc))
                };
                let Some(bar) = vmc_ref.bars.get(eval_idx) else {
                    continue;
                };
                let (Some(k), Some(d)) = (bar.stoch_k, bar.stoch_d) else {
                    continue;
                };
                next_val = Some(k);
                next_ref = Some(d);
                ref_val = Some(k);
                if alert.frequency == AlertFrequency::OncePerBarClose && eval_idx >= 1 {
                    let prev = vmc_ref.bars.get(eval_idx - 1);
                    fired = check_crossing_condition(
                        *condition,
                        prev.and_then(|b| b.stoch_k),
                        prev.and_then(|b| b.stoch_d),
                        k,
                        d,
                    );
                } else if rt.seeded {
                    fired = check_crossing_condition(*condition, rt.prev_val, rt.prev_ref, k, d);
                }
            }
            AlertTarget::RsiThreshold {
                period,
                condition,
                threshold,
            } => {
                let cfg = crate::indicators::RsiPaneConfig {
                    enabled: true,
                    period: (*period).max(2),
                    ma_period: 14,
                };
                let res = compute_rsi_pane(ctx.candles, &cfg);
                let Some(curr_rsi) = res.rsi.get(eval_idx).copied().flatten() else {
                    continue;
                };
                next_val = Some(curr_rsi);
                next_ref = Some(*threshold);
                ref_val = Some(curr_rsi);
                if alert.frequency == AlertFrequency::OncePerBarClose && eval_idx >= 1 {
                    let prev_rsi = res.rsi.get(eval_idx - 1).copied().flatten();
                    fired = check_crossing_condition(
                        *condition,
                        prev_rsi,
                        Some(*threshold),
                        curr_rsi,
                        *threshold,
                    );
                } else if rt.seeded
                    || matches!(
                        condition,
                        AlertCrossingCondition::GreaterThan | AlertCrossingCondition::LessThan
                    )
                {
                    fired = check_crossing_condition(
                        *condition,
                        rt.prev_val,
                        rt.prev_ref,
                        curr_rsi,
                        *threshold,
                    );
                }
            }
            AlertTarget::SupertrendFlip { bullish_only } => {
                let st_ref = if let Some(st) = ctx.supertrend {
                    st
                } else {
                    owned_st.get_or_insert_with(|| {
                        compute_supertrend(ctx.candles, &ctx.indicators.supertrend)
                    })
                };
                let flip = st_ref.flip.get(eval_idx).copied().flatten();
                let key = flip.map(|b| format!("st:{b}@{eval_bar_time}"));
                if !rt.seeded {
                    if let Some(k) = key {
                        rt.seen_signal_keys.insert(k);
                    }
                    rt.seeded = true;
                    continue;
                }
                if let (Some(is_bull), Some(k)) = (flip, key) {
                    let dir_ok = bullish_only.map(|want| want == is_bull).unwrap_or(true);
                    if dir_ok && !rt.seen_signal_keys.contains(&k) {
                        rt.seen_signal_keys.insert(k);
                        fired = true;
                        ref_val = st_ref.line.get(eval_idx).copied().flatten();
                    }
                }
            }
        }

        rt.seeded = true;
        if let Some(v) = next_val {
            rt.prev_val = Some(v);
        }
        if let Some(r) = next_ref {
            rt.prev_ref = Some(r);
        }

        if fired && !blocked {
            let next_status = if alert.frequency == AlertFrequency::Once {
                AlertStatus::Triggered
            } else {
                AlertStatus::Active
            };
            let sym = alert
                .market_key
                .split_once(':')
                .map(|(_, s)| s)
                .unwrap_or(&alert.market_key);
            let summary = format_target_summary(&target, ctx.price_decimals);
            let alert_name = if !alert.name.trim().is_empty() {
                alert.name.clone()
            } else {
                summary.clone()
            };
            let message = if !alert.note.trim().is_empty() {
                alert.note.clone()
            } else {
                format!(
                    "{sym} ({}) · {} @ {}",
                    alert.timeframe,
                    summary,
                    format_price(eval_price, ctx.price_decimals)
                )
            };
            let log = AlertTriggerLog {
                id: format!(
                    "al-log-{}-{}",
                    ctx.now_sec,
                    chrono::Utc::now().timestamp_subsec_nanos() & 0xFFFF
                ),
                alert_id: alert.id.clone(),
                market_key: alert.market_key.clone(),
                timeframe: alert.timeframe.clone(),
                alert_name,
                message,
                trigger_price: eval_price,
                reference_value: ref_val,
                triggered_at: ctx.now_sec,
                bar_time: eval_bar_time,
                read: false,
            };
            triggers.push(AlertTriggerEvent {
                alert_id: alert.id.clone(),
                next_status,
                trigger_price: eval_price,
                reference_value: ref_val,
                bar_time: eval_bar_time,
                log,
            });
        }
    }

    triggers
}

/// Generates a clean 16-bit mono 44.1kHz PCM WAV TradingView-style chime/bell/ping/urgent buffer
/// with zero external audio assets or crates.
pub fn synthesize_alert_wav(kind: AlertSoundKind) -> Vec<u8> {
    if kind == AlertSoundKind::None {
        return Vec::new();
    }
    let sample_rate = 22_050_u32;
    let tones: &[(f32, f32, f32, f32)] = match kind {
        AlertSoundKind::Chime => &[
            (1046.5, 0.00, 0.22, 0.24),
            (1318.5, 0.09, 0.24, 0.24),
            (1568.0, 0.18, 0.34, 0.26),
        ],
        AlertSoundKind::Bell => &[
            (880.0, 0.00, 0.42, 0.26),
            (1760.0, 0.00, 0.25, 0.11),
            (1318.5, 0.14, 0.40, 0.20),
        ],
        AlertSoundKind::Ping => &[(1396.9, 0.00, 0.26, 0.26)],
        AlertSoundKind::Urgent => &[
            (987.77, 0.00, 0.12, 0.26),
            (1318.5, 0.13, 0.12, 0.26),
            (987.77, 0.30, 0.12, 0.26),
            (1318.5, 0.43, 0.22, 0.28),
        ],
        AlertSoundKind::None => &[],
    };
    let total_sec = tones
        .iter()
        .map(|(_, st, dur, _)| st + dur)
        .fold(0.3_f32, f32::max)
        + 0.04;
    let num_samples = (total_sec * sample_rate as f32) as usize;
    let mut mix = vec![0.0_f32; num_samples];

    for &(freq, start, dur, amp) in tones {
        let i0 = (start * sample_rate as f32) as usize;
        let len = (dur * sample_rate as f32) as usize;
        for k in 0..len {
            let idx = i0 + k;
            if idx >= num_samples {
                break;
            }
            let t = k as f32 / sample_rate as f32;
            let attack = (t / 0.012).min(1.0);
            let decay = (-4.2 * (t / dur.max(0.01))).exp();
            let wave = (std::f32::consts::TAU * freq * t).sin();
            mix[idx] += wave * amp * attack * decay;
        }
    }

    let data_bytes = (num_samples * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1_u16.to_le_bytes()); // Mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2_u16.to_le_bytes());
    wav.extend_from_slice(&16_u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for s in mix {
        let clamped = (s.clamp(-0.98, 0.98) * 32767.0) as i16;
        wav.extend_from_slice(&clamped.to_le_bytes());
    }
    wav
}

/// Fires an optional Discord / Slack / generic JSON alert webhook.
pub async fn send_alert_webhook(
    client: &reqwest::Client,
    webhook_url: &str,
    log: &AlertTriggerLog,
) -> bool {
    let trimmed = webhook_url.trim();
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        return false;
    }
    let sym = log
        .market_key
        .split_once(':')
        .map(|(_, s)| s)
        .unwrap_or(&log.market_key);
    let payload = serde_json::json!({
        "content": format!("**{}** ({}) — **{}**\n{}", sym, log.timeframe, log.alert_name, log.message),
        "text": format!("{} ({}) — {}: {}", sym, log.timeframe, log.alert_name, log.message),
        "source": "OmaCharts",
        "alert_id": log.alert_id,
        "market_key": log.market_key,
        "timeframe": log.timeframe,
        "alert_name": log.alert_name,
        "message": log.message,
        "price": log.trigger_price,
        "reference_value": log.reference_value,
        "triggered_at": log.triggered_at,
    });
    client
        .post(trimmed)
        .json(&payload)
        .send()
        .await
        .map(|r| r.status().is_success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawings::{ChartPoint, LineStyleKind};

    fn test_candles(prices: &[f64]) -> Vec<Candle> {
        prices
            .iter()
            .enumerate()
            .map(|(i, &p)| Candle {
                time: 1_700_000_000 + i as i64 * 900,
                open: p - 0.5,
                high: p + 1.0,
                low: p - 1.0,
                close: p,
                volume: 1000.0,
                quote_volume: 1000.0 * p,
                taker_buy_volume: 600.0,
                trades: 10,
                global_volume: Some(5000.0),
            })
            .collect()
    }

    #[test]
    fn sloped_trendline_and_channel_alarms_fire_at_exact_interpolated_price() {
        let trendline = Drawing {
            id: "drw-tl-1".into(),
            market_key: "strike:ADA-USD".into(),
            geometry: DrawingGeometry::Trendline {
                p1: ChartPoint { time: 1_700_000_000, price: 100.0 },
                p2: ChartPoint { time: 1_700_000_900, price: 110.0 },
                extend_left: false,
                extend_right: true,
            },
            color: "#C084FC".into(),
            line_width: 2.0,
            line_style: LineStyleKind::Solid,
            locked: false,
            visible: true,
            label: None,
            updated_at: 1_700_000_000,
            deleted: false,
        };
        // At t = 1_700_001_800 (+2 intervals), extended trendline sits at 120.0
        assert_eq!(
            resolve_drawing_target_price(&trendline, DrawingAlertSubTarget::Line, 1_700_001_800, None),
            Some(120.0)
        );

        let alert = PriceAlert::new_with_target(
            "al-tl-1".into(),
            "strike:ADA-USD".into(),
            "15m".into(),
            AlertTarget::Drawing {
                drawing_id: "drw-tl-1".into(),
                drawing_kind: "trendline".into(),
                sub_target: DrawingAlertSubTarget::Line,
                fib_ratio: None,
                condition: AlertCrossingCondition::CrossingUp,
            },
            AlertFrequency::Once,
        );

        let candles = test_candles(&[115.0, 118.0, 119.0]);
        let cfg = IndicatorConfig::default();
        let mut rt = AlertRuntimeMap::new();

        // Tick 1 (seed below 120.0 -> must NOT fire)
        let ctx1 = AlertEvalContext {
            market_key: "strike:ADA-USD",
            timeframe: Some("15m"),
            live_price: 119.0,
            now_sec: 1_700_001_800,
            price_decimals: 2,
            candles: &candles,
            drawings: std::slice::from_ref(&trendline),
            indicators: &cfg,
            vmc_result: None,
            vrvp_profile: None,
            ema_series: &[],
            supertrend: None,
        };
        assert!(evaluate_alerts_for_context(std::slice::from_ref(&alert), &ctx1, &mut rt).is_empty());

        // Tick 2 (crosses above 120.0 -> fires!)
        let ctx2 = AlertEvalContext {
            live_price: 121.0,
            ..ctx1
        };
        let fired = evaluate_alerts_for_context(std::slice::from_ref(&alert), &ctx2, &mut rt);
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0].next_status, AlertStatus::Triggered);
        assert_eq!(fired[0].reference_value, Some(120.0));
    }

    #[test]
    fn ema_and_vrvp_indicator_alarms_fire_cleanly() {
        let mut prices: Vec<f64> = (0..40).map(|_| 100.0).collect();
        prices.push(98.0);
        let candles = test_candles(&prices);
        let cfg = IndicatorConfig::default();
        let mut rt = AlertRuntimeMap::new();

        let ema_alert = PriceAlert::new_with_target(
            "al-ema".into(),
            "strike:BTC-USD".into(),
            "15m".into(),
            AlertTarget::EmaPrice {
                ema_id: "ema-20".into(),
                period: 20,
                source: PriceSource::Close,
                condition: AlertCrossingCondition::CrossingUp,
            },
            AlertFrequency::OncePerBar,
        );
        let vrvp_alert = PriceAlert::new_with_target(
            "al-vrvp".into(),
            "strike:BTC-USD".into(),
            "15m".into(),
            AlertTarget::Vrvp {
                level: VrvpAlertLevel::Poc,
                condition: AlertCrossingCondition::CrossingUp,
            },
            AlertFrequency::Once,
        );
        let alerts = [ema_alert, vrvp_alert];

        // Seed at 98.0 (below EMA ~99.8 and POC ~100.0)
        let ctx1 = AlertEvalContext {
            market_key: "strike:BTC-USD",
            timeframe: Some("15m"),
            live_price: 98.0,
            now_sec: candles.last().unwrap().time,
            price_decimals: 2,
            candles: &candles,
            drawings: &[],
            indicators: &cfg,
            vmc_result: None,
            vrvp_profile: None,
            ema_series: &[],
            supertrend: None,
        };
        assert!(evaluate_alerts_for_context(&alerts, &ctx1, &mut rt).is_empty());

        // Cross up to 103.0 -> both EMA & VRVP POC fire!
        let ctx2 = AlertEvalContext {
            live_price: 103.0,
            ..ctx1
        };
        let fired = evaluate_alerts_for_context(&alerts, &ctx2, &mut rt);
        assert_eq!(fired.len(), 2);
    }

    #[test]
    fn wav_synthesis_produces_valid_riff_header() {
        let wav = synthesize_alert_wav(AlertSoundKind::Chime);
        assert!(wav.len() > 4000);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
    }
}
