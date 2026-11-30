use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum LineStyleKind {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum MagnetMode {
    Off,
    #[default]
    Weak,
    Strong,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ChartPoint {
    /// Unix timestamp in seconds (supports extrapolated future/past timestamps)
    pub time: i64,
    pub price: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FibLevel {
    pub ratio: f64,
    pub color: String,
    pub enabled: bool,
}

pub fn default_fib_levels() -> Vec<FibLevel> {
    vec![
        FibLevel { ratio: 0.0, color: "#94A3B8".into(), enabled: true },
        FibLevel { ratio: 0.236, color: "#F87171".into(), enabled: true },
        FibLevel { ratio: 0.382, color: "#FB923C".into(), enabled: true },
        FibLevel { ratio: 0.5, color: "#34D399".into(), enabled: true },
        FibLevel { ratio: 0.618, color: "#FACC15".into(), enabled: true },
        FibLevel { ratio: 0.65, color: "#EAB308".into(), enabled: true },
        FibLevel { ratio: 0.786, color: "#38BDF8".into(), enabled: true },
        FibLevel { ratio: 1.0, color: "#94A3B8".into(), enabled: true },
        FibLevel { ratio: 1.618, color: "#C084FC".into(), enabled: true },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum DrawingGeometry {
    Trendline { p1: ChartPoint, p2: ChartPoint, extend_left: bool, extend_right: bool },
    Ray { p1: ChartPoint, p2: ChartPoint },
    Extended { p1: ChartPoint, p2: ChartPoint },
    HLine { price: f64 },
    HRay { p1: ChartPoint },
    VLine { time: i64 },
    Channel { p1: ChartPoint, p2: ChartPoint, p3: ChartPoint, fill_opacity: f32 },
    Fib { p1: ChartPoint, p2: ChartPoint, levels: Vec<FibLevel>, extend_right: bool, fill_opacity: f32 },
    Rect { p1: ChartPoint, p2: ChartPoint, fill_opacity: f32, show_midline: bool },
    LongPos { entry: ChartPoint, stop_price: f64, target_price: f64, end_time: i64, leverage: f64 },
    ShortPos { entry: ChartPoint, stop_price: f64, target_price: f64, end_time: i64, leverage: f64 },
    Frvp { start_time: i64, end_time: i64, row_count: usize, value_area_pct: f64 },
    Measure { p1: ChartPoint, p2: ChartPoint },
    Brush { points: Vec<ChartPoint> },
    Text { point: ChartPoint, text: String, font_size: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum DrawingTool {
    #[default]
    Cursor,
    Trendline,
    Ray,
    Extended,
    HLine,
    HRay,
    VLine,
    Channel,
    Fib,
    Rect,
    LongPos,
    ShortPos,
    Frvp,
    Measure,
    Brush,
    Text,
}

impl DrawingTool {
    pub fn label(self) -> &'static str {
        match self {
            DrawingTool::Cursor => "Crosshair / Select",
            DrawingTool::Trendline => "Trend Line",
            DrawingTool::Ray => "Ray",
            DrawingTool::Extended => "Extended Line",
            DrawingTool::HLine => "Horizontal Line",
            DrawingTool::HRay => "Horizontal Ray",
            DrawingTool::VLine => "Vertical Line",
            DrawingTool::Channel => "Parallel Channel",
            DrawingTool::Fib => "Fib Retracement",
            DrawingTool::Rect => "Rectangle / Zone",
            DrawingTool::LongPos => "Long Position (R:R)",
            DrawingTool::ShortPos => "Short Position (R:R)",
            DrawingTool::Frvp => "Fixed Range Vol Profile",
            DrawingTool::Measure => "Price / Date Measure",
            DrawingTool::Brush => "Brush Freehand",
            DrawingTool::Text => "Text Note",
        }
    }

    pub fn shortcut(self) -> Option<&'static str> {
        match self {
            DrawingTool::Cursor => Some("Esc"),
            DrawingTool::Trendline => Some("Alt+T"),
            DrawingTool::Ray => Some("Alt+R"),
            DrawingTool::Extended => None,
            DrawingTool::HLine => Some("Alt+H"),
            DrawingTool::HRay => None,
            DrawingTool::VLine => Some("Alt+V"),
            DrawingTool::Channel => None,
            DrawingTool::Fib => Some("Alt+F"),
            DrawingTool::Rect => Some("Alt+B"),
            DrawingTool::LongPos => Some("Alt+L"),
            DrawingTool::ShortPos => Some("Alt+S"),
            DrawingTool::Frvp => Some("Alt+P"),
            DrawingTool::Measure => None,
            DrawingTool::Brush => None,
            DrawingTool::Text => None,
        }
    }
}

/// Editable anchor handle on a placed drawing (TradingView-style endpoint & edge dragging).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawingHandle {
    P1,
    P2,
    P3,
    Target,
    Stop,
    StartEdge,
    EndEdge,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Drawing {
    pub id: String,
    pub market_key: String,
    pub color: String,
    pub line_width: f32,
    pub line_style: LineStyleKind,
    pub locked: bool,
    pub visible: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub geometry: DrawingGeometry,
    pub updated_at: i64,
    #[serde(default)]
    pub deleted: bool,
}

impl Drawing {
    pub fn translate(&mut self, dt: i64, dp: f64) {
        let shift = |pt: &mut ChartPoint| {
            pt.time += dt;
            pt.price += dp;
        };
        match &mut self.geometry {
            DrawingGeometry::Trendline { p1, p2, .. }
            | DrawingGeometry::Ray { p1, p2 }
            | DrawingGeometry::Extended { p1, p2 }
            | DrawingGeometry::Fib { p1, p2, .. }
            | DrawingGeometry::Rect { p1, p2, .. }
            | DrawingGeometry::Measure { p1, p2 } => {
                shift(p1);
                shift(p2);
            }
            DrawingGeometry::HLine { price } => *price += dp,
            DrawingGeometry::HRay { p1 } => shift(p1),
            DrawingGeometry::VLine { time } => *time += dt,
            DrawingGeometry::Channel { p1, p2, p3, .. } => {
                shift(p1);
                shift(p2);
                shift(p3);
            }
            DrawingGeometry::LongPos { entry, stop_price, target_price, end_time, .. }
            | DrawingGeometry::ShortPos { entry, stop_price, target_price, end_time, .. } => {
                shift(entry);
                *stop_price += dp;
                *target_price += dp;
                *end_time += dt;
            }
            DrawingGeometry::Frvp { start_time, end_time, .. } => {
                *start_time += dt;
                *end_time += dt;
            }
            DrawingGeometry::Brush { points } => {
                for pt in points {
                    shift(pt);
                }
            }
            DrawingGeometry::Text { point, .. } => shift(point),
        }
    }

    /// Updates a single control handle independently (endpoint, channel width, TP/SL, or FRVP edge).
    pub fn set_handle(&mut self, handle: DrawingHandle, pt: ChartPoint) {
        match (&mut self.geometry, handle) {
            (
                DrawingGeometry::Trendline { p1, .. }
                | DrawingGeometry::Ray { p1, .. }
                | DrawingGeometry::Extended { p1, .. }
                | DrawingGeometry::Fib { p1, .. }
                | DrawingGeometry::Rect { p1, .. }
                | DrawingGeometry::Measure { p1, .. }
                | DrawingGeometry::HRay { p1 },
                DrawingHandle::P1,
            ) => *p1 = pt,
            (
                DrawingGeometry::Trendline { p2, .. }
                | DrawingGeometry::Ray { p2, .. }
                | DrawingGeometry::Extended { p2, .. }
                | DrawingGeometry::Fib { p2, .. }
                | DrawingGeometry::Rect { p2, .. }
                | DrawingGeometry::Measure { p2, .. },
                DrawingHandle::P2,
            ) => *p2 = pt,
            (DrawingGeometry::Channel { p1, .. }, DrawingHandle::P1) => *p1 = pt,
            (DrawingGeometry::Channel { p2, .. }, DrawingHandle::P2) => *p2 = pt,
            (DrawingGeometry::Channel { p3, .. }, DrawingHandle::P3) => *p3 = pt,
            (DrawingGeometry::HLine { price }, _) => *price = pt.price,
            (DrawingGeometry::VLine { time }, _) => *time = pt.time,
            (
                DrawingGeometry::LongPos {
                    entry, end_time, ..
                }
                | DrawingGeometry::ShortPos {
                    entry, end_time, ..
                },
                DrawingHandle::P1,
            ) => {
                let span = (*end_time - entry.time).max(60);
                *entry = pt;
                if *end_time <= entry.time {
                    *end_time = entry.time + span;
                }
            }
            (
                DrawingGeometry::LongPos { target_price, .. }
                | DrawingGeometry::ShortPos { target_price, .. },
                DrawingHandle::Target,
            ) => *target_price = pt.price.max(0.0),
            (
                DrawingGeometry::LongPos { stop_price, .. }
                | DrawingGeometry::ShortPos { stop_price, .. },
                DrawingHandle::Stop,
            ) => *stop_price = pt.price.max(0.0),
            (
                DrawingGeometry::LongPos {
                    entry, end_time, ..
                }
                | DrawingGeometry::ShortPos {
                    entry, end_time, ..
                },
                DrawingHandle::EndEdge,
            ) => *end_time = pt.time.max(entry.time + 60),
            (DrawingGeometry::Frvp { start_time, .. }, DrawingHandle::StartEdge) => {
                *start_time = pt.time;
            }
            (DrawingGeometry::Frvp { end_time, .. }, DrawingHandle::EndEdge) => {
                *end_time = pt.time;
            }
            (DrawingGeometry::Text { point, .. }, _) => *point = pt,
            _ => {}
        }
    }
}

pub fn dist_to_segment(px: f32, py: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len_sq = dx * dx + dy * dy;
    if len_sq < 1e-6 {
        return (px - x1).hypot(py - y1);
    }
    let t = (((px - x1) * dx + (py - y1) * dy) / len_sq).clamp(0.0, 1.0);
    (px - (x1 + t * dx)).hypot(py - (y1 + t * dy))
}
