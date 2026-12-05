//! Crisp 20×20 GPU vector icons matching TradingView's familiar left drawing toolbar iconography.
//! Rendered natively via Rune `Shape` — sharp at every DPI with zero unreadable Unicode glyphs.

use crate::theme::hsv_color;
use omacharts_core::drawings::DrawingTool;
use rune::{Color, El, LineCap, Shape, canvas};

fn circle_dot(sh: Shape, cx: f32, cy: f32, r: f32, stroke_col: Color, fill_col: Color) -> Shape {
    let ro = r + 1.25;
    sh.rounded_rect([cx - ro, cy - ro, ro * 2.0, ro * 2.0], ro, stroke_col)
        .rounded_rect([cx - r, cy - r, r * 2.0, r * 2.0], r, fill_col)
}

fn solid_dot(sh: Shape, cx: f32, cy: f32, r: f32, col: Color) -> Shape {
    sh.rounded_rect([cx - r, cy - r, r * 2.0, r * 2.0], r, col)
}

pub fn tool_icon(tool: DrawingTool, col: Color, bg: Color) -> El {
    let sh = match tool {
        DrawingTool::Cursor => {
            // TradingView dotted crosshair (+)
            Shape::new()
                .line([10.0, 2.5], [10.0, 7.2], 1.6, LineCap::Round, col)
                .line([10.0, 12.8], [10.0, 17.5], 1.6, LineCap::Round, col)
                .line([2.5, 10.0], [7.2, 10.0], 1.6, LineCap::Round, col)
                .line([12.8, 10.0], [17.5, 10.0], 1.6, LineCap::Round, col)
                .rounded_rect([8.7, 8.7, 2.6, 2.6], 1.3, col)
        }
        DrawingTool::Trendline => {
            // Exact TradingView Trend Line: diagonal segment with two crisp hollow endpoint circles
            let s = Shape::new().line([4.5, 15.5], [15.5, 4.5], 1.65, LineCap::Round, col);
            let s = circle_dot(s, 4.5, 15.5, 1.5, col, bg);
            circle_dot(s, 15.5, 4.5, 1.5, col, bg)
        }
        DrawingTool::Ray => {
            // Diagonal ray starting at a hollow node and extending past upper-right
            let s = Shape::new()
                .line([4.0, 16.0], [17.0, 3.0], 1.65, LineCap::Round, col)
                .line([13.0, 3.0], [17.0, 3.0], 1.5, LineCap::Round, col)
                .line([17.0, 7.0], [17.0, 3.0], 1.5, LineCap::Round, col);
            let s = circle_dot(s, 4.2, 15.8, 1.5, col, bg);
            circle_dot(s, 10.0, 10.0, 1.3, col, bg)
        }
        DrawingTool::Extended => {
            // Infinite diagonal line with two interior nodes
            let s = Shape::new().line([2.5, 17.5], [17.5, 2.5], 1.65, LineCap::Round, col);
            let s = circle_dot(s, 7.0, 13.0, 1.4, col, bg);
            circle_dot(s, 13.0, 7.0, 1.4, col, bg)
        }
        DrawingTool::HLine => {
            // Exact TradingView Horizontal Line: full-width rule with centered hollow circle
            let s = Shape::new().line([2.2, 10.0], [17.8, 10.0], 1.7, LineCap::Round, col);
            circle_dot(s, 10.0, 10.0, 1.6, col, bg)
        }
        DrawingTool::HRay => {
            // Horizontal ray from left node extending to right edge
            let s = Shape::new()
                .line([5.0, 10.0], [17.8, 10.0], 1.7, LineCap::Round, col)
                .line([14.8, 7.2], [17.8, 10.0], 1.5, LineCap::Round, col)
                .line([14.8, 12.8], [17.8, 10.0], 1.5, LineCap::Round, col);
            circle_dot(s, 4.8, 10.0, 1.6, col, bg)
        }
        DrawingTool::VLine => {
            // Vertical line with centered hollow circle
            let s = Shape::new().line([10.0, 2.2], [10.0, 17.8], 1.7, LineCap::Round, col);
            circle_dot(s, 10.0, 10.0, 1.6, col, bg)
        }
        DrawingTool::Channel => {
            // Parallel Channel: two parallel diagonal lines + faint midline + anchor circles
            let s = Shape::new()
                .fill(vec![[3.0, 12.0], [14.0, 3.5], [17.0, 8.0], [6.0, 16.5]], col.alpha(0.16))
                .line([3.0, 12.0], [14.0, 3.5], 1.6, LineCap::Round, col)
                .line([6.0, 16.5], [17.0, 8.0], 1.6, LineCap::Round, col)
                .line([5.5, 13.5], [14.5, 6.5], 0.9, LineCap::Round, col.alpha(0.5));
            let s = circle_dot(s, 3.4, 11.8, 1.3, col, bg);
            let s = circle_dot(s, 13.8, 3.7, 1.3, col, bg);
            circle_dot(s, 11.5, 12.2, 1.3, col, bg)
        }
        DrawingTool::Fib => {
            // Exact TradingView Fib Retracement: 4 horizontal level lines + 2 diagonal anchor circles
            let s = Shape::new()
                .line([2.5, 4.0], [17.5, 4.0], 1.5, LineCap::Round, col)
                .line([2.5, 8.0], [17.5, 8.0], 1.2, LineCap::Round, col.alpha(0.75))
                .line([2.5, 12.0], [17.5, 12.0], 1.2, LineCap::Round, col.alpha(0.75))
                .line([2.5, 16.0], [17.5, 16.0], 1.5, LineCap::Round, col);
            let s = circle_dot(s, 5.5, 16.0, 1.4, col, bg);
            circle_dot(s, 14.5, 4.0, 1.4, col, bg)
        }
        DrawingTool::Rect => {
            // Crisp Rectangle / Zone box with corner anchor circles
            let s = Shape::new()
                .rect([3.8, 5.2, 12.4, 9.6], col.alpha(0.16))
                .stroke_with(
                    vec![[3.8, 5.2], [16.2, 5.2], [16.2, 14.8], [3.8, 14.8]],
                    true,
                    1.6,
                    LineCap::Round,
                    col,
                );
            let s = circle_dot(s, 3.8, 5.2, 1.35, col, bg);
            circle_dot(s, 16.2, 14.8, 1.35, col, bg)
        }
        DrawingTool::Brush => {
            // TradingView Paintbrush / Highlighter stroke
            Shape::new()
                .line([15.8, 4.2], [8.0, 12.0], 2.2, LineCap::Round, col)
                .line([8.0, 12.0], [5.5, 14.5], 3.2, LineCap::Round, col)
                .line([5.5, 14.5], [3.5, 16.2], 1.6, LineCap::Round, col)
                .line([3.5, 16.5], [16.5, 16.5], 1.1, LineCap::Round, col.alpha(0.45))
        }
        DrawingTool::Text => {
            // Bold classic TradingView serif `T`
            Shape::new()
                .line([4.0, 4.2], [16.0, 4.2], 2.0, LineCap::Round, col)
                .line([4.0, 4.2], [4.0, 6.4], 1.6, LineCap::Round, col)
                .line([16.0, 4.2], [16.0, 6.4], 1.6, LineCap::Round, col)
                .line([10.0, 4.5], [10.0, 16.2], 2.1, LineCap::Round, col)
                .line([7.2, 16.2], [12.8, 16.2], 1.7, LineCap::Round, col)
        }
        DrawingTool::LongPos => {
            // TradingView Long Position R:R box (taller upper reward box, lower risk box, entry line)
            let s = Shape::new()
                .rect([3.2, 3.5, 13.6, 8.2], col.alpha(0.24))
                .rect([3.2, 11.7, 13.6, 4.8], col.alpha(0.08))
                .stroke_with(
                    vec![[3.2, 3.5], [16.8, 3.5], [16.8, 16.5], [3.2, 16.5]],
                    true,
                    1.45,
                    LineCap::Round,
                    col,
                )
                .line([3.2, 11.7], [16.8, 11.7], 1.6, LineCap::Butt, col);
            let s = circle_dot(s, 3.2, 11.7, 1.3, col, bg);
            circle_dot(s, 10.0, 3.5, 1.3, col, bg)
        }
        DrawingTool::ShortPos => {
            // TradingView Short Position R:R box (upper stop box, taller lower target box)
            let s = Shape::new()
                .rect([3.2, 3.5, 13.6, 4.8], col.alpha(0.08))
                .rect([3.2, 8.3, 13.6, 8.2], col.alpha(0.24))
                .stroke_with(
                    vec![[3.2, 3.5], [16.8, 3.5], [16.8, 16.5], [3.2, 16.5]],
                    true,
                    1.45,
                    LineCap::Round,
                    col,
                )
                .line([3.2, 8.3], [16.8, 8.3], 1.6, LineCap::Butt, col);
            let s = circle_dot(s, 3.2, 8.3, 1.3, col, bg);
            circle_dot(s, 10.0, 16.5, 1.3, col, bg)
        }
        DrawingTool::Frvp => {
            // Fixed-Range Volume Profile: vertical left/right bounds + horizontal histogram bars
            Shape::new()
                .line([3.5, 3.2], [3.5, 16.8], 1.5, LineCap::Round, col)
                .line([16.5, 3.2], [16.5, 16.8], 1.2, LineCap::Round, col.alpha(0.65))
                .rect([4.8, 4.5, 5.2, 2.0], col.alpha(0.65))
                .rect([4.8, 7.5, 9.4, 2.2], col)
                .rect([4.8, 10.7, 7.6, 2.0], col.alpha(0.8))
                .rect([4.8, 13.7, 4.2, 2.0], col.alpha(0.55))
        }
        DrawingTool::Measure => {
            // Exact TradingView Ruler icon: diagonal ruler body with tick marks
            Shape::new()
                .stroke_with(
                    vec![[3.0, 13.2], [13.2, 3.0], [17.0, 6.8], [6.8, 17.0]],
                    true,
                    1.5,
                    LineCap::Round,
                    col,
                )
                .line([6.4, 9.8], [8.1, 11.5], 1.3, LineCap::Round, col)
                .line([8.8, 7.4], [10.8, 9.4], 1.3, LineCap::Round, col)
                .line([11.2, 5.0], [12.9, 6.7], 1.3, LineCap::Round, col)
        }
    };
    canvas(sh).size(20.0, 20.0)
}

/// TradingView U-shaped Horseshoe Magnet icon
pub fn icon_magnet(col: Color, strong: bool) -> El {
    let mut sh = Shape::new()
        .line([5.2, 4.2], [5.2, 11.2], 2.0, LineCap::Butt, col)
        .line([14.8, 4.2], [14.8, 11.2], 2.0, LineCap::Butt, col)
        .stroke(
            vec![
                [5.2, 11.0],
                [5.6, 13.6],
                [7.4, 15.5],
                [10.0, 16.2],
                [12.6, 15.5],
                [14.4, 13.6],
                [14.8, 11.0],
            ],
            2.0,
            col,
        )
        .line([4.1, 6.6], [6.3, 6.6], 1.4, LineCap::Butt, col.alpha(0.6))
        .line([13.7, 6.6], [15.9, 6.6], 1.4, LineCap::Butt, col.alpha(0.6));
    if strong {
        sh = solid_dot(sh, 10.0, 4.8, 2.0, col);
    }
    canvas(sh).size(20.0, 20.0)
}

/// TradingView "Stay in Drawing Mode" icon (pencil + small lock dot)
pub fn icon_stay_drawing(col: Color) -> El {
    let sh = Shape::new()
        .line([4.2, 15.8], [13.5, 6.5], 1.7, LineCap::Round, col)
        .line([13.5, 6.5], [15.5, 8.5], 1.7, LineCap::Round, col)
        .line([15.5, 8.5], [6.2, 17.0], 1.7, LineCap::Round, col)
        .line([4.2, 15.8], [6.2, 17.0], 1.5, LineCap::Round, col)
        .rounded_rect([12.5, 12.2, 5.2, 4.2], 1.0, col.alpha(0.9))
        .stroke(vec![[13.8, 12.2], [13.8, 10.6], [16.4, 10.6], [16.4, 12.2]], 1.3, col);
    canvas(sh).size(20.0, 20.0)
}

/// TradingView Padlock icon (Lock / Unlock drawings)
pub fn icon_lock(col: Color, locked: bool) -> El {
    let shackle = if locked {
        vec![[6.8, 9.2], [6.8, 6.0], [8.0, 4.5], [12.0, 4.5], [13.2, 6.0], [13.2, 9.2]]
    } else {
        vec![[6.8, 9.2], [6.8, 6.0], [8.0, 4.5], [12.0, 4.5], [13.2, 6.0]]
    };
    let sh = Shape::new()
        .stroke(shackle, 1.6, col)
        .rounded_rect([4.6, 9.2, 10.8, 7.6], 1.8, if locked { col.alpha(0.25) } else { Color::TRANSPARENT })
        .stroke_with(
            vec![[4.6, 9.2], [15.4, 9.2], [15.4, 16.8], [4.6, 16.8]],
            true,
            1.5,
            LineCap::Round,
            col,
        )
        .rounded_rect([9.0, 12.0, 2.0, 2.6], 1.0, col);
    canvas(sh).size(20.0, 20.0)
}

/// TradingView Eye icon (Show / Hide drawings)
pub fn icon_eye(col: Color, hidden: bool) -> El {
    let mut sh = Shape::new()
        .stroke(
            vec![[2.5, 10.0], [5.8, 6.2], [10.0, 5.2], [14.2, 6.2], [17.5, 10.0]],
            1.55,
            col,
        )
        .stroke(
            vec![[2.5, 10.0], [5.8, 13.8], [10.0, 14.8], [14.2, 13.8], [17.5, 10.0]],
            1.55,
            col,
        );
    sh = solid_dot(sh, 10.0, 10.0, 2.3, col);
    if hidden {
        sh = sh.line([3.5, 16.5], [16.5, 3.5], 1.8, LineCap::Round, col);
    }
    canvas(sh).size(20.0, 20.0)
}

pub fn icon_undo(col: Color) -> El {
    let sh = Shape::new()
        .stroke(vec![[7.8, 5.2], [4.2, 8.6], [7.8, 12.0]], 1.65, col)
        .stroke(
            vec![[4.6, 8.6], [12.5, 8.6], [15.2, 10.2], [15.8, 12.6], [14.6, 15.0], [11.5, 15.6]],
            1.65,
            col,
        );
    canvas(sh).size(20.0, 20.0)
}

pub fn icon_redo(col: Color) -> El {
    let sh = Shape::new()
        .stroke(vec![[12.2, 5.2], [15.8, 8.6], [12.2, 12.0]], 1.65, col)
        .stroke(
            vec![[15.4, 8.6], [7.5, 8.6], [4.8, 10.2], [4.2, 12.6], [5.4, 15.0], [8.5, 15.6]],
            1.65,
            col,
        );
    canvas(sh).size(20.0, 20.0)
}

pub fn icon_trash(col: Color) -> El {
    let sh = Shape::new()
        .line([3.8, 5.8], [16.2, 5.8], 1.6, LineCap::Round, col)
        .line([7.8, 3.6], [12.2, 3.6], 1.6, LineCap::Round, col)
        .stroke(vec![[5.4, 5.8], [6.4, 16.5], [13.6, 16.5], [14.6, 5.8]], 1.55, col)
        .line([8.4, 8.8], [8.7, 13.8], 1.35, LineCap::Round, col)
        .line([11.6, 8.8], [11.3, 13.8], 1.35, LineCap::Round, col);
    canvas(sh).size(20.0, 20.0)
}

pub fn icon_clone(col: Color) -> El {
    let sh = Shape::new()
        .stroke_with(
            vec![[7.0, 7.0], [16.2, 7.0], [16.2, 16.2], [7.0, 16.2]],
            true,
            1.45,
            LineCap::Round,
            col,
        )
        .stroke(vec![[12.8, 7.0], [12.8, 3.8], [3.8, 3.8], [3.8, 12.8], [7.0, 12.8]], 1.45, col);
    canvas(sh).size(18.0, 18.0)
}

/// Crisp 16×16 TradingView-style alarm bell vector icon.
pub fn icon_bell(col: Color, filled: bool) -> El {
    let body = vec![
        [8.0, 2.3],
        [5.6, 3.0],
        [4.2, 5.2],
        [4.0, 8.8],
        [2.6, 11.4],
        [13.4, 11.4],
        [12.0, 8.8],
        [11.8, 5.2],
        [10.4, 3.0],
    ];
    let mut sh = Shape::new();
    if filled {
        sh = sh.fill(body.clone(), col.alpha(0.28));
    }
    sh = sh
        .stroke_with(body, true, 1.45, LineCap::Round, col)
        .line([8.0, 1.4], [8.0, 2.4], 1.5, LineCap::Round, col)
        .line([6.4, 13.4], [9.6, 13.4], 1.7, LineCap::Round, col);
    canvas(sh).size(16.0, 16.0)
}

/// Crisp 14×14 pause icon.
pub fn icon_pause(col: Color) -> El {
    let sh = Shape::new()
        .line([5.0, 3.5], [5.0, 10.5], 1.8, LineCap::Round, col)
        .line([9.0, 3.5], [9.0, 10.5], 1.8, LineCap::Round, col);
    canvas(sh).size(14.0, 14.0)
}

/// Crisp 14×14 play/resume icon.
pub fn icon_play(col: Color) -> El {
    let sh = Shape::new().fill(vec![[4.2, 3.0], [11.2, 7.0], [4.2, 11.0]], col);
    canvas(sh).size(14.0, 14.0)
}

/// Interactive GPU-accelerated polar HSV Color Wheel (48 hue sectors × 6 radial rings).
pub fn color_wheel_el(hue: f32, sat: f32, val: f32, size: f32) -> El {
    let cx = size * 0.5;
    let cy = size * 0.5;
    let max_r = size * 0.45;
    let sectors = 48usize;
    let rings = 6usize;
    let mut sh = Shape::new();

    for ring in 0..rings {
        let r0 = (ring as f32 / rings as f32) * max_r;
        let r1 = ((ring + 1) as f32 / rings as f32) * max_r;
        let s_mid = (ring as f32 + 0.55) / rings as f32;
        for sec in 0..sectors {
            let a0 = (sec as f32 / sectors as f32) * std::f32::consts::TAU;
            let a1 = ((sec + 1) as f32 / sectors as f32) * std::f32::consts::TAU;
            let h_deg = ((sec as f32 + 0.5) / sectors as f32) * 360.0;
            let col = hsv_color(h_deg, s_mid.clamp(0.0, 1.0), val.clamp(0.08, 1.0));
            let p00 = [cx + r0 * a0.cos(), cy + r0 * a0.sin()];
            let p10 = [cx + r1 * a0.cos(), cy + r1 * a0.sin()];
            let p11 = [cx + r1 * a1.cos(), cy + r1 * a1.sin()];
            let p01 = [cx + r0 * a1.cos(), cy + r0 * a1.sin()];
            sh = sh.fill(vec![p00, p10, p11, p01], col);
        }
    }

    // Crisp dark/white outer rim
    let mut rim = Vec::with_capacity(49);
    for i in 0..=48 {
        let a = (i as f32 / 48.0) * std::f32::consts::TAU;
        rim.push([cx + max_r * a.cos(), cy + max_r * a.sin()]);
    }
    sh = sh.stroke(rim, 1.1, Color::WHITE.alpha(0.22));

    // Selection handle reticle
    let ang = hue.to_radians();
    let dist = sat.clamp(0.0, 1.0) * max_r;
    let hx = cx + dist * ang.cos();
    let hy = cy + dist * ang.sin();
    let picked = hsv_color(hue, sat, val);
    sh = sh
        .rounded_rect([hx - 7.5, hy - 7.5, 15.0, 15.0], 7.5, Color::BLACK.alpha(0.65))
        .rounded_rect([hx - 6.0, hy - 6.0, 12.0, 12.0], 6.0, Color::WHITE)
        .rounded_rect([hx - 4.2, hy - 4.2, 8.4, 8.4], 4.2, picked);

    canvas(sh).size(size, size)
}

/// Interactive Brightness (Value) gradient slider bar for the HSV Color Wheel popover.
pub fn brightness_bar_el(hue: f32, sat: f32, val: f32, width: f32, height: f32) -> El {
    let steps = 28usize;
    let bar_h = 10.0_f32;
    let y0 = (height - bar_h) * 0.5;
    let mut sh = Shape::new();
    let seg_w = width / steps as f32;
    for i in 0..steps {
        let v = (i as f32 + 0.5) / steps as f32;
        let col = hsv_color(hue, sat, v);
        sh = sh.rect([i as f32 * seg_w, y0, seg_w + 0.6, bar_h], col);
    }
    sh = sh.stroke_with(
        vec![
            [0.5, y0],
            [width - 0.5, y0],
            [width - 0.5, y0 + bar_h],
            [0.5, y0 + bar_h],
        ],
        true,
        0.9,
        LineCap::Butt,
        Color::WHITE.alpha(0.22),
    );
    let tx = (val.clamp(0.05, 1.0) * width).clamp(6.0, width - 6.0);
    let ty = height * 0.5;
    let cur = hsv_color(hue, sat, val);
    sh = sh
        .rounded_rect([tx - 6.5, ty - 6.5, 13.0, 13.0], 6.5, Color::BLACK.alpha(0.65))
        .rounded_rect([tx - 5.2, ty - 5.2, 10.4, 10.4], 5.2, Color::WHITE)
        .rounded_rect([tx - 3.6, ty - 3.6, 7.2, 7.2], 3.6, cur);
    canvas(sh).size(width, height)
}

/// Crisp 16×16 magnifying glass icon for TradingView search bars.
pub fn icon_search(col: Color) -> El {
    let mut ring = Vec::with_capacity(17);
    let (cx, cy, r) = (6.8_f32, 6.8_f32, 4.4_f32);
    for i in 0..=16 {
        let ang = (i as f32 / 16.0) * std::f32::consts::TAU;
        ring.push([cx + r * ang.cos(), cy + r * ang.sin()]);
    }
    let sh = Shape::new()
        .stroke(ring, 1.5, col)
        .line([10.1, 10.1], [14.0, 14.0], 1.75, LineCap::Round, col);
    canvas(sh).size(16.0, 16.0)
}

/// Crisp 15×15 settings gear icon for indicator parameter rows.
pub fn icon_gear(col: Color) -> El {
    let (cx, cy) = (7.5_f32, 7.5_f32);
    let mut inner = Vec::with_capacity(13);
    for i in 0..=12 {
        let ang = (i as f32 / 12.0) * std::f32::consts::TAU;
        inner.push([cx + 2.2 * ang.cos(), cy + 2.2 * ang.sin()]);
    }
    let mut outer = Vec::with_capacity(13);
    for i in 0..=12 {
        let ang = (i as f32 / 12.0) * std::f32::consts::TAU;
        outer.push([cx + 4.3 * ang.cos(), cy + 4.3 * ang.sin()]);
    }
    let mut sh = Shape::new()
        .stroke(outer, 1.35, col)
        .stroke(inner, 1.25, col);
    for k in 0..6 {
        let ang = (k as f32 / 6.0) * std::f32::consts::TAU;
        sh = sh.line(
            [cx + 4.2 * ang.cos(), cy + 4.2 * ang.sin()],
            [cx + 6.1 * ang.cos(), cy + 6.1 * ang.sin()],
            1.65,
            LineCap::Round,
            col,
        );
    }
    canvas(sh).size(15.0, 15.0)
}

/// Crisp tiny corner chevron indicator on grouped left-rail tools.
pub fn icon_corner_caret(col: Color) -> El {
    let sh = Shape::new().fill(vec![[5.5, 1.5], [5.5, 5.5], [1.5, 5.5]], col);
    canvas(sh).size(6.0, 6.0)
}

/// Crisp 15×15 5-point vector star for starring timeframes & favorites.
pub fn icon_star(col: Color, filled: bool) -> El {
    let (cx, cy) = (7.5_f32, 7.6_f32);
    let (r_out, r_in) = (5.8_f32, 2.5_f32);
    let mut pts = Vec::with_capacity(10);
    for i in 0..10 {
        let r = if i % 2 == 0 { r_out } else { r_in };
        let ang = (i as f32 * 36.0 - 90.0).to_radians();
        pts.push([cx + r * ang.cos(), cy + r * ang.sin()]);
    }
    let sh = if filled {
        Shape::new()
            .fill(pts.clone(), col)
            .stroke_with(pts, true, 1.0, LineCap::Round, col)
    } else {
        Shape::new().stroke_with(pts, true, 1.2, LineCap::Round, col)
    };
    canvas(sh).size(15.0, 15.0)
}

/// Crisp 14×14 plus icon for "+ Add custom interval..."
pub fn icon_plus(col: Color) -> El {
    let sh = Shape::new()
        .line([7.0, 2.6], [7.0, 11.4], 1.5, LineCap::Round, col)
        .line([2.6, 7.0], [11.4, 7.0], 1.5, LineCap::Round, col);
    canvas(sh).size(14.0, 14.0)
}

/// Crisp 12×12 vertical chevron (up or down) for collapsible sections & dropdowns.
pub fn icon_chevron_v(col: Color, up: bool) -> El {
    let pts = if up {
        vec![[2.6, 7.6], [6.0, 4.2], [9.4, 7.6]]
    } else {
        vec![[2.6, 4.4], [6.0, 7.8], [9.4, 4.4]]
    };
    let sh = Shape::new().stroke(pts, 1.4, col);
    canvas(sh).size(12.0, 12.0)
}

/// Crisp 12×12 close/remove `×` icon for deleting custom timeframes.
pub fn icon_close_sm(col: Color) -> El {
    let sh = Shape::new()
        .line([3.2, 3.2], [8.8, 8.8], 1.4, LineCap::Round, col)
        .line([8.8, 3.2], [3.2, 8.8], 1.4, LineCap::Round, col);
    canvas(sh).size(12.0, 12.0)
}

/// Crisp 15×15 right-sidebar panel toggle icon (replaces Unicode `»` / `«`).
pub fn icon_panel_right(col: Color, open: bool) -> El {
    let mut sh = Shape::new()
        .stroke_with(
            vec![[1.5, 2.5], [13.5, 2.5], [13.5, 12.5], [1.5, 12.5]],
            true,
            1.25,
            LineCap::Butt,
            col,
        )
        .line([9.5, 2.5], [9.5, 12.5], 1.2, LineCap::Butt, col);
    if open {
        sh = sh.rect([10.0, 3.1, 3.0, 8.8], col.alpha(0.35));
    }
    canvas(sh).size(15.0, 15.0)
}

/// Visual stroke-width & dash-pattern preview for the Floating Drawing Toolbar popovers.
pub fn icon_line_style(style: omacharts_core::drawings::LineStyleKind, width: f32, col: Color) -> El {
    let w = width.clamp(1.2, 4.0);
    let y = 7.0;
    let sh = match style {
        omacharts_core::drawings::LineStyleKind::Solid => {
            Shape::new().line([2.0, y], [26.0, y], w, LineCap::Round, col)
        }
        omacharts_core::drawings::LineStyleKind::Dashed => Shape::new()
            .line([2.0, y], [8.5, y], w, LineCap::Round, col)
            .line([12.0, y], [18.5, y], w, LineCap::Round, col)
            .line([22.0, y], [26.0, y], w, LineCap::Round, col),
        omacharts_core::drawings::LineStyleKind::Dotted => Shape::new()
            .line([3.0, y], [3.5, y], w, LineCap::Round, col)
            .line([9.5, y], [10.0, y], w, LineCap::Round, col)
            .line([16.0, y], [16.5, y], w, LineCap::Round, col)
            .line([22.5, y], [23.0, y], w, LineCap::Round, col),
    };
    canvas(sh).size(28.0, 14.0)
}

/// Authentic OmaCharts "Omarchy Broken-O + Breakout Pulse" vector brand emblem for the Top Bar.
pub fn icon_omacharts_brand(col_o: Color, col_pulse: Color, col_peak: Color, size: f32) -> El {
    let s = size / 24.0;
    let p = |x: f32, y: f32| -> [f32; 2] { [x * s, y * s] };
    let polys: &[&[[f32; 2]]] = &[
        &[[3.4, 3.4], [17.1, 3.4], [16.0, 4.9], [3.4, 4.9]],
        &[[3.4, 15.8], [3.4, 4.9], [4.9, 4.9], [4.9, 13.8]],
        &[[19.1, 8.0], [20.6, 5.9], [20.6, 19.1], [19.1, 19.1]],
        &[[6.2, 19.1], [12.6, 19.1], [12.6, 20.6], [5.1, 20.6]],
        &[[13.9, 19.1], [20.6, 19.1], [20.6, 20.6], [13.9, 20.6]],
        &[[6.1, 6.1], [12.7, 6.1], [12.7, 7.6], [6.1, 7.6]],
        &[[6.1, 12.1], [6.1, 7.6], [7.6, 7.6], [7.6, 10.2]],
        &[[16.4, 11.7], [17.9, 9.7], [17.9, 16.4], [16.4, 16.4]],
        &[[8.3, 16.4], [17.9, 16.4], [17.9, 17.9], [7.2, 17.9]],
        &[[11.1, 4.9], [12.7, 4.9], [12.7, 6.1], [11.1, 6.1]],
        &[[11.1, 17.9], [12.6, 17.9], [12.6, 19.1], [11.1, 19.1]],
        &[[4.9, 11.2], [6.1, 11.2], [6.1, 12.1], [5.6, 12.8], [4.9, 12.8]],
    ];
    let mut sh = Shape::new();
    for poly in polys {
        sh = sh.fill(poly.iter().map(|&[x, y]| p(x, y)).collect::<Vec<_>>(), col_o);
    }
    sh = sh.stroke_with(
        vec![p(2.5, 20.5), p(9.8, 10.8), p(12.5, 13.5), p(20.1, 2.9)],
        false,
        2.15 * s,
        LineCap::Butt,
        col_pulse,
    );
    let r = 1.65 * s;
    sh = sh.rounded_rect([20.3 * s - r, 2.7 * s - r, r * 2.0, r * 2.0], r, col_peak);
    canvas(sh).size(size, size)
}

/// Renders the real official cached brand PNG/SVG via Rune's GPU `ImageCache` when available,
/// seamlessly falling back to the local vector brand mark while the logo downloads.
pub fn asset_brand_el(
    symbol_or_base: &str,
    official: Option<&rune::Image>,
    fallback_bg: Color,
    size: f32,
) -> El {
    if let Some(img) = official
        && img.size().is_some()
    {
        return rune::el()
            .size(size, size)
            .radius(size * 0.5)
            .pixels_fit(img.pixels(), rune::SurfaceFit::Fill);
    }
    asset_brand_icon(symbol_or_base, fallback_bg, size)
}

/// Crisp GPU vector brand logos for crypto, Cardano, equities, indices & commodities.
/// Rendered natively at `size × size` in the Watchlist, Symbol Search, and Top Bar.
pub fn asset_brand_icon(symbol_or_base: &str, fallback_bg: Color, size: f32) -> El {
    let clean = symbol_or_base
        .rsplit_once(':')
        .map(|(_, s)| s)
        .unwrap_or(symbol_or_base)
        .trim()
        .to_ascii_uppercase();
    let base = clean
        .split(['-', '/', '_'])
        .next()
        .unwrap_or(clean.as_str())
        .trim_end_matches("USDT")
        .trim_end_matches("USDC")
        .trim_end_matches("PERP");

    let s = size / 24.0;
    let p = |x: f32, y: f32| -> [f32; 2] { [x * s, y * s] };
    let circ = |sh: Shape, cx: f32, cy: f32, r: f32, col: Color| -> Shape {
        sh.rounded_rect([(cx - r) * s, (cy - r) * s, r * 2.0 * s, r * 2.0 * s], r * s, col)
    };
    let ring = |cx: f32, cy: f32, r: f32| -> Vec<[f32; 2]> {
        (0..=24)
            .map(|i| {
                let a = (i as f32 / 24.0) * std::f32::consts::TAU;
                [(cx + r * a.cos()) * s, (cy + r * a.sin()) * s]
            })
            .collect()
    };

    let bg = |hex: u32| -> Color {
        rune::color::hex(&format!("#{hex:06X}")).unwrap_or(fallback_bg)
    };

    let sh: Option<Shape> = match base {
        "BTC" | "XBT" | "WBTC" => {
            let mut sh = circ(Shape::new(), 12.0, 12.0, 11.6, bg(0xF7931A));
            sh = sh
                .line(p(10.0, 5.2), p(10.0, 18.8), 1.65 * s, LineCap::Round, Color::WHITE)
                .line(p(12.6, 5.2), p(12.6, 7.6), 1.5 * s, LineCap::Round, Color::WHITE)
                .line(p(12.6, 16.4), p(12.6, 18.8), 1.5 * s, LineCap::Round, Color::WHITE)
                .stroke(
                    vec![
                        p(8.4, 7.5), p(13.6, 7.5), p(15.2, 8.6), p(15.2, 10.6), p(13.6, 11.8), p(9.6, 11.8),
                    ],
                    1.75 * s,
                    Color::WHITE,
                )
                .stroke(
                    vec![
                        p(9.6, 11.8), p(14.2, 11.8), p(15.8, 13.0), p(15.8, 15.2), p(14.0, 16.5), p(8.4, 16.5),
                    ],
                    1.75 * s,
                    Color::WHITE,
                );
            Some(sh)
        }
        "ADA" => {
            let mut sh = circ(Shape::new(), 12.0, 12.0, 11.6, bg(0x0033AD));
            for i in 0..6 {
                let a = (i as f32 * 60.0).to_radians();
                sh = circ(sh, 12.0 + 3.0 * a.cos(), 12.0 + 3.0 * a.sin(), 1.15, Color::WHITE);
            }
            for i in 0..6 {
                let a = (i as f32 * 60.0 + 30.0).to_radians();
                sh = circ(sh, 12.0 + 5.7 * a.cos(), 12.0 + 5.7 * a.sin(), 0.85, Color::WHITE);
            }
            for i in 0..6 {
                let a = (i as f32 * 60.0).to_radians();
                sh = circ(sh, 12.0 + 7.9 * a.cos(), 12.0 + 7.9 * a.sin(), 0.65, Color::WHITE);
            }
            Some(sh)
        }
        "NIGHT" => {
            let mut sh = circ(Shape::new(), 12.0, 12.0, 11.6, bg(0x13111C));
            sh = sh
                .stroke(ring(12.0, 12.0, 11.1), 0.9 * s, bg(0x3D3358))
                .stroke(ring(12.0, 12.0, 5.9), 1.7 * s, bg(0xEDE7F8));
            sh = circ(sh, 10.6, 12.0, 4.4, Color::WHITE);
            sh = circ(sh, 13.2, 12.0, 3.8, bg(0x13111C));
            sh = circ(sh, 14.8, 9.4, 1.15, bg(0xC084FC));
            Some(sh)
        }
        "SOL" => {
            let mut sh = circ(Shape::new(), 12.0, 12.0, 11.6, bg(0x11111A));
            sh = sh
                .stroke(ring(12.0, 12.0, 11.1), 0.8 * s, bg(0x2D2442))
                .fill(vec![p(7.5, 7.2), p(17.6, 7.2), p(16.0, 9.3), p(5.9, 9.3)], bg(0x9945FF))
                .fill(vec![p(5.9, 10.9), p(16.0, 10.9), p(17.6, 13.0), p(7.5, 13.0)], bg(0x45B9DF))
                .fill(vec![p(7.5, 14.6), p(17.6, 14.6), p(16.0, 16.7), p(5.9, 16.7)], bg(0x14F195));
            Some(sh)
        }
        "ETH" | "WETH" => {
            let mut sh = circ(Shape::new(), 12.0, 12.0, 11.6, bg(0x627EEA));
            sh = sh
                .fill(vec![p(12.0, 4.6), p(16.4, 12.1), p(12.0, 14.6), p(7.6, 12.1)], Color::WHITE.alpha(0.92))
                .fill(vec![p(12.0, 4.6), p(16.4, 12.1), p(12.0, 10.4)], Color::WHITE)
                .fill(vec![p(12.0, 15.6), p(16.4, 13.1), p(12.0, 19.4), p(7.6, 13.1)], Color::WHITE.alpha(0.85));
            Some(sh)
        }
        "XRP" => {
            let mut sh = circ(Shape::new(), 12.0, 12.0, 11.6, bg(0x1B2026));
            sh = sh
                .stroke(vec![p(7.0, 7.4), p(12.0, 11.4), p(17.0, 7.4)], 1.85 * s, Color::WHITE)
                .stroke(vec![p(7.0, 16.6), p(12.0, 12.6), p(17.0, 16.6)], 1.85 * s, Color::WHITE);
            Some(sh)
        }
        "SUI" => {
            let mut sh = circ(Shape::new(), 12.0, 12.0, 11.6, bg(0x4DA2FF));
            sh = sh
                .fill(vec![p(12.0, 5.2), p(16.8, 13.2), p(15.2, 17.6), p(12.0, 18.8), p(8.8, 17.6), p(7.2, 13.2)], Color::WHITE)
                .line(p(9.0, 13.8), p(15.0, 13.8), 1.35 * s, LineCap::Round, bg(0x4DA2FF));
            Some(sh)
        }
        "HYPE" => {
            let mut sh = circ(Shape::new(), 12.0, 12.0, 11.6, bg(0x0B2623));
            sh = circ(sh, 9.2, 12.0, 3.3, bg(0x50E3C2));
            sh = circ(sh, 15.2, 11.8, 3.7, bg(0x50E3C2));
            sh = sh.rounded_rect([8.8 * s, 10.6 * s, 6.4 * s, 2.8 * s], 1.2 * s, bg(0x50E3C2));
            Some(sh)
        }
        "LINK" => {
            let mut sh = circ(Shape::new(), 12.0, 12.0, 11.6, bg(0x2A5ADA));
            let hex: Vec<[f32; 2]> = (0..=6)
                .map(|i| {
                    let a = (i as f32 * 60.0 - 90.0).to_radians();
                    p(12.0 + 6.2 * a.cos(), 12.0 + 6.2 * a.sin())
                })
                .collect();
            sh = sh.stroke(hex, 2.2 * s, Color::WHITE);
            Some(sh)
        }
        "AVAX" => {
            let mut sh = circ(Shape::new(), 12.0, 12.0, 11.6, bg(0xE84142));
            sh = sh
                .fill(vec![p(12.0, 6.0), p(6.6, 16.6), p(10.0, 16.6), p(12.0, 12.4), p(14.0, 16.6), p(17.4, 16.6)], Color::WHITE);
            Some(sh)
        }
        "BNB" => {
            let mut sh = circ(Shape::new(), 12.0, 12.0, 11.6, bg(0xF3BA2F));
            let dark = bg(0x18181B);
            sh = sh
                .fill(vec![p(12.0, 9.6), p(14.4, 12.0), p(12.0, 14.4), p(9.6, 12.0)], dark)
                .stroke(vec![p(8.2, 9.8), p(12.0, 6.0), p(15.8, 9.8)], 1.65 * s, dark)
                .stroke(vec![p(8.2, 14.2), p(12.0, 18.0), p(15.8, 14.2)], 1.65 * s, dark);
            Some(sh)
        }
        "NVDA" => {
            let mut sh = circ(Shape::new(), 12.0, 12.0, 11.6, bg(0x76B900));
            sh = sh
                .stroke(vec![p(5.8, 12.0), p(12.0, 7.2), p(18.2, 12.0), p(12.0, 16.8), p(5.8, 12.0)], 1.65 * s, Color::WHITE);
            sh = circ(sh, 12.0, 12.0, 2.2, Color::WHITE);
            Some(sh)
        }
        "TSLA" => {
            let mut sh = circ(Shape::new(), 12.0, 12.0, 11.6, bg(0xE31937));
            sh = sh
                .line(p(6.8, 7.6), p(17.2, 7.6), 1.9 * s, LineCap::Round, Color::WHITE)
                .fill(vec![p(8.4, 9.8), p(15.6, 9.8), p(12.0, 18.4)], Color::WHITE);
            Some(sh)
        }
        "SPY" | "QQQ" | "IWM" | "DIA" | "SP500" | "NAS100" => {
            let mut sh = circ(Shape::new(), 12.0, 12.0, 11.6, bg(0x1C1829));
            sh = sh
                .rounded_rect([7.0 * s, 12.8 * s, 2.4 * s, 4.4 * s], 0.8 * s, bg(0xC084FC))
                .rounded_rect([10.8 * s, 9.8 * s, 2.4 * s, 7.4 * s], 0.8 * s, bg(0xC084FC))
                .rounded_rect([14.6 * s, 6.8 * s, 2.4 * s, 10.4 * s], 0.8 * s, bg(0x26A69A));
            Some(sh)
        }
        "XAU" | "GOLD" | "GC=F" | "GLD" => {
            let mut sh = circ(Shape::new(), 12.0, 12.0, 11.6, bg(0xC88A04));
            sh = sh.fill(vec![p(8.0, 9.6), p(16.0, 9.6), p(18.0, 15.6), p(6.0, 15.6)], bg(0xFEF3C7));
            Some(sh)
        }
        "XAG" | "SILVER" | "SI=F" | "SLV" => {
            let mut sh = circ(Shape::new(), 12.0, 12.0, 11.6, bg(0x52525B));
            sh = sh.fill(vec![p(8.0, 9.6), p(16.0, 9.6), p(18.0, 15.6), p(6.0, 15.6)], bg(0xF4F4F5));
            Some(sh)
        }
        _ => None,
    };

    if let Some(shape) = sh {
        canvas(shape).size(size, size)
    } else {
        let letters: String = base.chars().take(2).collect();
        rune::el()
            .size(size, size)
            .radius(size * 0.5)
            .fill(fallback_bg)
            .center()
            .child(
                rune::text(letters)
                    .font(rune::TextStyle::new((size * 0.36).max(8.0), 700.0).mono())
                    .color(Color::WHITE),
            )
    }
}
