use crate::icons::{icon_close_sm, icon_gear};
use crate::oscillators_render::{build_extra_osc_pane, enabled_extra_oscillators};
use crate::state::{AppState, ChartDragMode, DrawingPopover, TileRuntime, fit_tile_viewport};
use crate::theme::{OmaTheme, c, contrast_fg, hex_color};
use chrono::{DateTime, Utc};
use omacharts_core::alerts::{AlertStatus, AlertTarget, resolve_drawing_target_price};
use omacharts_core::db::TileState;
use omacharts_core::drawings::{
    ChartPoint, Drawing, DrawingGeometry, DrawingHandle, DrawingTool, LineStyleKind, MagnetMode,
    default_fib_levels, dist_to_segment,
};
use omacharts_core::indicators::{VrvpDisplayMode, VrvpRowsLayout};
use omacharts_core::indicators::vmc::{DivKind, DivSource, VmcSignalKind};
use omacharts_core::indicators::vrvp::{
    EffectiveVolumeSource, compute_volume_profile, compute_volume_profile_with_layout,
};
use omacharts_core::types::{
    Candle, CandleStyle, MarketInfo, ProviderId, compute_heikin_ashi, format_compact, format_price,
    next_bar_close, parse_timeframe_seconds,
};
use rune::{
    Align, Color, Cursor, Cx, Drag, El, LineCap, Phase, PointerEvent, Shape, Spring, TextEdit,
    TextStyle, Tx, WheelEvent, canvas, col, el, row, text,
};

pub const MIN_BAR_SPACING: f64 = 0.25;
pub const MIN_VISIBLE_BARS: f64 = 2.0;
pub const TIME_AXIS_H: f32 = 26.0;

/// Adaptive TradingView right price-axis width based on formatted price string length.
pub fn compute_axis_w(candles: &[Candle], decimals: u8) -> f32 {
    let sample = candles.last().map(|c| c.close).unwrap_or(1.0);
    let price_str = format_price(sample, decimals);
    // Reserve clean room for price ticks, live Mark price + countdown pill, and `POC <price>` tag
    let chars = (price_str.len() + 4).max(11) as f32;
    (chars * 6.6 + 16.0).clamp(86.0, 122.0)
}

/// Exact TradingView `lightweight-charts` candlestick body width formula
/// (ported from `src/renderers/optimal-bar-width.ts`).
fn optimal_candlestick_width(bar_spacing: f32) -> f32 {
    let special_from = 2.5_f32;
    let special_to = 4.0_f32;
    let special_coeff = 3.0_f32;
    if bar_spacing >= special_from && bar_spacing <= special_to {
        return special_coeff;
    }
    let reducing_coeff = 0.2_f32;
    let coeff = 1.0
        - (reducing_coeff * (bar_spacing.max(special_to) - special_to).atan())
            / std::f32::consts::FRAC_PI_2;
    let res = (bar_spacing * coeff).floor();
    res.min(bar_spacing.floor()).max(1.0)
}

/// Picks a clean TradingView-style bar interval for bottom time ticks so labels never collide
/// or jitter when resizing or zooming.
fn nice_bar_step(bar_spacing: f64, min_label_px: f64) -> usize {
    let raw = (min_label_px / bar_spacing.max(MIN_BAR_SPACING)).ceil() as usize;
    const STEPS: &[usize] = &[
        1, 2, 3, 4, 5, 6, 8, 10, 12, 15, 20, 24, 30, 40, 50, 60, 80, 100, 120, 150, 200, 250, 300,
        400, 500, 1000,
    ];
    for &s in STEPS {
        if s >= raw {
            return s;
        }
    }
    raw.max(1)
}

fn clamp_right_offset(right_offset: f64, candle_count: usize, visible_bars: f64) -> f64 {
    let min_ro = -((candle_count as f64) - MIN_VISIBLE_BARS).max(0.0);
    let max_ro = (visible_bars - MIN_VISIBLE_BARS).max(8.0);
    right_offset.clamp(min_ro, max_ro)
}

#[derive(Clone, Copy)]
pub struct ChartTransform {
    pub plot_w: f32,
    pub plot_h: f32,
    pub bar_spacing: f64,
    pub right_edge: f64,
    pub vis_start: f64,
    pub p_min: f64,
    pub p_max: f64,
    /// TradingView `priceScale.scaleMargins` top padding in pixels
    pub top_px: f32,
    /// Height in pixels mapped between `p_min` and `p_max` (inside top/bottom scaleMargins)
    pub internal_h: f32,
    pub log_scale: bool,
    pub bar_step_sec: i64,
    pub first_bar_time: i64,
    pub candle_count: usize,
}

impl ChartTransform {
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        candles: &[Candle],
        bar_spacing: f64,
        right_offset: f64,
        auto_scale: bool,
        manual_price_range: Option<(f64, f64)>,
        log_scale: bool,
        show_volume_bars: bool,
        timeframe: &str,
        plot_w: f32,
        plot_h: f32,
    ) -> Self {
        let bar_step_sec = parse_timeframe_seconds(timeframe).unwrap_or(900);
        let first_bar_time = candles.first().map(|c| c.time).unwrap_or(0);
        let n = candles.len();
        let plot_w = plot_w.max(40.0);
        let plot_h = plot_h.max(40.0);

        let max_bs = (plot_w as f64 * 0.5).max(50.0);
        let bar_spacing = bar_spacing.clamp(MIN_BAR_SPACING, max_bs);
        let vis_count = (plot_w as f64 / bar_spacing).max(MIN_VISIBLE_BARS);
        let base_index = n.saturating_sub(1) as f64;
        let right_offset = clamp_right_offset(right_offset, n, vis_count);
        let right_edge = base_index + right_offset;
        let vis_start = right_edge - vis_count + 0.5;

        let i0 = (vis_start.floor().max(0.0) as usize).min(n.saturating_sub(1));
        let i1 = (right_edge.ceil().max(0.0) as usize).min(n.saturating_sub(1));

        let (mut p_min, mut p_max) = if !auto_scale
            && let Some((mlo, mhi)) = manual_price_range
            && mlo.is_finite()
            && mhi.is_finite()
            && mhi > mlo
        {
            (mlo, mhi)
        } else {
            let mut lo = f64::INFINITY;
            let mut hi = f64::NEG_INFINITY;
            if n > 0 && i0 <= i1 {
                for bar in &candles[i0..=i1] {
                    if bar.low < lo {
                        lo = bar.low;
                    }
                    if bar.high > hi {
                        hi = bar.high;
                    }
                }
            }
            if (!lo.is_finite() || !hi.is_finite() || hi <= lo) && n > 0 {
                for bar in candles {
                    if bar.low < lo {
                        lo = bar.low;
                    }
                    if bar.high > hi {
                        hi = bar.high;
                    }
                }
            }
            if !lo.is_finite() || !hi.is_finite() || hi <= lo {
                (0.0, 1.0)
            } else {
                (lo, hi)
            }
        };

        if log_scale {
            p_min = p_min.max(1e-8);
            p_max = p_max.max(p_min * 1.001);
        }

        // Exact TradingView `scaleMargins` (adapted softly when split-pane height is compact)
        let compact = plot_h < 220.0;
        let top_margin = if compact { 0.10_f32 } else { 0.14_f32 };
        let bot_margin = if show_volume_bars {
            if compact { 0.12_f32 } else { 0.16_f32 }
        } else if compact {
            0.06_f32
        } else {
            0.09_f32
        };
        let top_px = plot_h * top_margin;
        let internal_h = (plot_h * (1.0 - top_margin - bot_margin)).max(16.0);

        Self {
            plot_w,
            plot_h,
            bar_spacing,
            right_edge,
            vis_start,
            p_min,
            p_max,
            top_px,
            internal_h,
            log_scale,
            bar_step_sec,
            first_bar_time,
            candle_count: n,
        }
    }

    /// TradingView `timeScale.indexToCoordinate`: anchors to the right edge so resizing preserves bar width!
    pub fn idx_to_x(&self, idx: f64) -> f32 {
        let bars_from_right = self.right_edge - idx;
        self.plot_w - ((bars_from_right + 0.5) * self.bar_spacing) as f32
    }

    /// TradingView `timeScale.coordinateToLogical`: exact inverse of `idx_to_x`.
    pub fn x_to_idx(&self, x: f32) -> f64 {
        let bars_from_right = ((self.plot_w - x) as f64 / self.bar_spacing) - 0.5;
        self.right_edge - bars_from_right
    }

    /// TradingView `priceScale.priceToCoordinate`: maps `[p_min..p_max]` inside `scaleMargins`.
    pub fn price_to_y(&self, price: f64) -> f32 {
        let frac = if self.log_scale {
            let lmin = self.p_min.max(1e-8).ln();
            let lmax = self.p_max.max(1e-8).ln();
            let lp = price.max(1e-8).ln();
            (lp - lmin) / (lmax - lmin).max(1e-9)
        } else {
            (price - self.p_min) / (self.p_max - self.p_min).max(1e-9)
        };
        self.top_px + ((1.0 - frac) * self.internal_h as f64) as f32
    }

    /// TradingView `priceScale.coordinateToPrice`: exact inverse of `price_to_y`.
    pub fn y_to_price(&self, y: f32) -> f64 {
        let frac = 1.0 - ((y - self.top_px) as f64 / self.internal_h as f64);
        if self.log_scale {
            let lmin = self.p_min.max(1e-8).ln();
            let lmax = self.p_max.max(1e-8).ln();
            (lmin + frac * (lmax - lmin)).exp()
        } else {
            self.p_min + frac * (self.p_max - self.p_min)
        }
    }

    pub fn time_to_x(&self, candles: &[Candle], time: i64) -> f32 {
        if candles.is_empty() {
            return 0.0;
        }
        let idx = match candles.binary_search_by_key(&time, |c| c.time) {
            Ok(i) => i as f64,
            Err(0) => (time - candles[0].time) as f64 / self.bar_step_sec as f64,
            Err(i) if i >= candles.len() => {
                let last = candles.len() - 1;
                last as f64 + (time - candles[last].time) as f64 / self.bar_step_sec as f64
            }
            Err(i) => {
                let t0 = candles[i - 1].time;
                let t1 = candles[i].time;
                let denom = (t1 - t0).max(1) as f64;
                (i - 1) as f64 + (time - t0) as f64 / denom
            }
        };
        self.idx_to_x(idx)
    }

    pub fn x_to_time(&self, candles: &[Candle], x: f32) -> i64 {
        if candles.is_empty() {
            return self.first_bar_time;
        }
        let idx = self.x_to_idx(x).round() as isize;
        if idx < 0 {
            candles[0].time + idx as i64 * self.bar_step_sec
        } else if (idx as usize) >= candles.len() {
            let extra = idx as usize - (candles.len() - 1);
            candles[candles.len() - 1].time + extra as i64 * self.bar_step_sec
        } else {
            candles[idx as usize].time
        }
    }

    pub fn snap_point(&self, candles: &[Candle], x: f32, y: f32, magnet: MagnetMode) -> ChartPoint {
        let raw_time = self.x_to_time(candles, x);
        let raw_price = self.y_to_price(y);
        if magnet == MagnetMode::Off || candles.is_empty() {
            return ChartPoint {
                time: raw_time,
                price: raw_price,
            };
        }
        // NEVER clamp into candle indices when dragging past the last bar into future right space
        // or before bar 0 — lets lines drag out freely across the entire canvas!
        let raw_idx = self.x_to_idx(x).round() as isize;
        if raw_idx < 0 || (raw_idx as usize) >= candles.len() {
            return ChartPoint {
                time: raw_time,
                price: raw_price,
            };
        }
        let idx = raw_idx as usize;
        let bar_x = self.idx_to_x(idx as f64);
        let max_dx = (self.bar_spacing as f32 * 0.75).max(12.0);
        if (bar_x - x).abs() > max_dx {
            return ChartPoint {
                time: raw_time,
                price: raw_price,
            };
        }
        let bar = &candles[idx];
        let ohlc = [bar.high, bar.low, bar.open, bar.close];
        let mut best_p = raw_price;
        let mut best_dist = f32::INFINITY;
        for p in ohlc {
            let py = self.price_to_y(p);
            let d = (py - y).abs();
            if d < best_dist {
                best_dist = d;
                best_p = p;
            }
        }
        let threshold = match magnet {
            MagnetMode::Weak => 16.0,
            MagnetMode::Strong => f32::INFINITY,
            MagnetMode::Off => 0.0,
        };
        ChartPoint {
            time: bar.time,
            price: if best_dist <= threshold { best_p } else { raw_price },
        }
    }

    pub fn visible_index_range(&self) -> (usize, usize) {
        if self.candle_count == 0 {
            return (0, 0);
        }
        let i0 = (self.vis_start.floor().max(0.0) as usize).min(self.candle_count - 1);
        let i1 = (self.right_edge.ceil().max(0.0) as usize).min(self.candle_count - 1);
        (i0, i1)
    }

    /// Strict visible bar-center range for VRVP so offscreen edge bars don't ambush the profile.
    pub fn vrvp_index_range(&self) -> (usize, usize) {
        if self.candle_count == 0 {
            return (0, 0);
        }
        let max_idx = self.candle_count - 1;
        let i0 = (self.vis_start.round().max(0.0) as usize).min(max_idx);
        let i1 = (self.right_edge.round().max(0.0) as usize).clamp(i0, max_idx);
        (i0, i1)
    }
}

/// Renders one complete interactive chart tile (Main Price + EMAs + VRVP + Drawings + VMC Cipher B).
/// Uses Rune's synchronous `cx.layout_size` settle loop + proportional flex weights so resizing
/// the window, Hyprland tiling, collapsing the sidebar, or dragging the VMC pane splitter settles
/// in the exact same frame with zero lag or candle stretching!
pub fn chart_tile_view(s: &AppState, cx: &Cx<AppState>, tile: &TileState, is_active: bool) -> El {
    let t = &s.theme;
    let market = s.market_for_key(&tile.market_key);
    let rt = s.runtimes.get(&tile.id);
    let show_vmc = s.workspace.indicators.vmc.enabled;
    let extra_oscs = enabled_extra_oscillators(s);
    let has_any_osc = show_vmc || !extra_oscs.is_empty();
    let total_oscs = usize::from(show_vmc) + extra_oscs.len();
    let vmc_frac = rt
        .map(|r| r.vmc_frac)
        .unwrap_or(0.28)
        .clamp(0.14, if total_oscs > 1 { 0.68 } else { 0.65 });

    let tile_key = format!("tile-{}", tile.id);
    let main_key = format!("main-pane-{}", tile.id);
    let vmc_key = format!("vmc-pane-{}", tile.id);

    let live_tile_size = cx
        .layout_size(&tile_key)
        .or_else(|| rt.map(|r| r.tile_size))
        .unwrap_or([1136.0, 854.0]);
    let live_main_size = cx
        .layout_size(&main_key)
        .or_else(|| rt.map(|r| r.main_size))
        .unwrap_or([1136.0, 616.0]);
    let live_vmc_size = cx
        .layout_size(&vmc_key)
        .or_else(|| rt.map(|r| r.vmc_size))
        .unwrap_or([1136.0, 238.0]);

    let axis_w = rt
        .map(|r| compute_axis_w(&r.candles, market.price_decimals))
        .unwrap_or(86.0);

    let osc_total_frac = if !has_any_osc {
        0.0
    } else if total_oscs == 1 {
        vmc_frac
    } else {
        // Give stacked oscillators extra breathing room automatically while respecting user splitter drag
        (vmc_frac + 0.08 * (total_oscs.saturating_sub(1) as f32)).clamp(0.24, 0.68)
    };
    let main_grow = if has_any_osc {
        (1.0 - osc_total_frac).max(0.25)
    } else {
        1.0
    };
    let main_el = build_main_pane(s, tile, &market, rt, live_main_size, axis_w, main_grow);

    let tid_tile_layout = tile.id.clone();
    let mut tile_col = col()
        .key(tile_key)
        .instant_changes()
        .motion(Spring::NONE)
        .grow(1.0)
        .shrink()
        .min_w(160.0)
        .min_h(0.0)
        .fill(t.bg)
        .border(
            if is_active { 1.0 } else { 0.5 },
            if is_active { t.accent.alpha(0.55) } else { t.border },
        )
        .on_layout_tx(move |st: &mut AppState, rect: [f32; 4], tx: &mut Tx| {
            if let Some(r) = st.runtimes.get_mut(&tid_tile_layout)
                && ((r.tile_size[0] - rect[2]).abs() > 0.5 || (r.tile_size[1] - rect[3]).abs() > 0.5)
            {
                tx.instant();
                r.tile_size = [rect[2], rect[3]];
            }
        })
        .child(main_el);

    if has_any_osc {
        let tid_split_drag = tile.id.clone();
        let tid_split_dbl = tile.id.clone();
        let tile_h_snap = live_tile_size[1].max(220.0);

        let splitter = el()
            .key(format!("vmc-splitter-{}", tile.id))
            .instant_changes()
            .motion(Spring::NONE)
            .w_full()
            .h(5.0)
            .hit()
            .cursor(Cursor::ResizeNs)
            .fill(Color::TRANSPARENT)
            .hover_fill(t.accent.alpha(0.32))
            .center()
            .child(
                el()
                    .key(format!("vmc-div-{}", tile.id))
                    .w_full()
                    .h(1.0)
                    .fill(t.border_strong),
            )
            .on_drag(move |st: &mut AppState, d: &mut Drag, tx: &mut Tx| {
                tx.instant();
                match d.phase {
                    Phase::Down => {
                        if let Some(r) = st.runtimes.get(&tid_split_drag) {
                            st.drag_mode = Some(ChartDragMode::ResizeVmcPane {
                                tile_id: tid_split_drag.clone(),
                                start_frac: r.vmc_frac,
                                tile_h: r.tile_size[1].max(tile_h_snap),
                            });
                        }
                    }
                    Phase::Move => {
                        if let Some(ChartDragMode::ResizeVmcPane {
                            tile_id,
                            start_frac,
                            tile_h,
                        }) = st.drag_mode.clone()
                            && let Some(r) = st.runtimes.get_mut(&tile_id)
                        {
                            r.vmc_frac = (start_frac - d.dy / tile_h.max(200.0)).clamp(0.14, 0.65);
                        }
                    }
                    Phase::Up => {
                        if let Some(ChartDragMode::ResizeVmcPane {
                            tile_id,
                            start_frac,
                            ..
                        }) = st.drag_mode.take()
                            && d.cancelled()
                            && let Some(r) = st.runtimes.get_mut(&tile_id)
                        {
                            r.vmc_frac = start_frac;
                        }
                    }
                }
            })
            .on_double_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                tx.instant();
                if let Some(r) = st.runtimes.get_mut(&tid_split_dbl) {
                    r.vmc_frac = 0.28;
                }
            });

        let mut osc_stack = col()
            .key(format!("osc-stack-{}", tile.id))
            .instant_changes()
            .motion(Spring::NONE)
            .w_full()
            .grow(osc_total_frac)
            .shrink()
            .min_h(80.0);

        let mut added = 0usize;
        if show_vmc {
            let vmc_weight = if extra_oscs.is_empty() { 1.0 } else { 1.35 };
            let vmc_el = build_vmc_pane(s, tile, rt, live_vmc_size, axis_w, vmc_weight);
            osc_stack = osc_stack.child(vmc_el);
            added += 1;
        }
        for kind in extra_oscs {
            if added > 0 {
                osc_stack = osc_stack.child(
                    el()
                        .key(format!("osc-sep-{}-{}", kind.id(), tile.id))
                        .w_full()
                        .h(1.0)
                        .fill(t.border_strong),
                );
            }
            let pane_el = build_extra_osc_pane(s, cx, tile, rt, kind, axis_w, 1.0);
            osc_stack = osc_stack.child(pane_el);
            added += 1;
        }

        tile_col = tile_col.child(splitter).child(osc_stack);
    }

    // Dock shared Time X-Axis + A/L corner controls at the VERY bottom of the tile (below all oscillators!)
    tile_col = tile_col.child(build_time_axis_strip(s, tile, rt, live_tile_size[0], axis_w));

    let tid_click = tile.id.clone();
    tile_col.on_background_press(move |st: &mut AppState| {
        if st.workspace.active_tile_id != tid_click {
            st.workspace.active_tile_id = tid_click.clone();
            st.restart_active_ws();
        }
    })
}

fn build_main_pane(
    s: &AppState,
    tile: &TileState,
    market: &MarketInfo,
    rt_opt: Option<&TileRuntime>,
    live_size: [f32; 2],
    axis_w: f32,
    pane_grow: f32,
) -> El {
    let t = &s.theme;
    let Some(rt) = rt_opt else {
        return el().w_full().grow(pane_grow).fill(t.bg);
    };

    let total_w = live_size[0].max(200.0);
    let total_h = live_size[1].max(110.0);
    let plot_w = (total_w - axis_w).max(80.0);
    let plot_h = total_h.max(60.0);

    let ha_owned: Vec<Candle> = if tile.candle_style == CandleStyle::HeikinAshi {
        compute_heikin_ashi(&rt.candles)
    } else {
        Vec::new()
    };
    let display_bars: &[Candle] = if tile.candle_style == CandleStyle::HeikinAshi {
        &ha_owned
    } else {
        &rt.candles
    };

    let xf = ChartTransform::build(
        display_bars,
        rt.bar_spacing,
        rt.right_offset,
        rt.auto_scale,
        rt.manual_price_range,
        tile.log_scale,
        s.workspace.indicators.show_volume_bars,
        &tile.timeframe,
        plot_w,
        plot_h,
    );
    let (vis_i0, vis_i1) = xf.visible_index_range();

    let mut sh = Shape::new();
    let mut axis_labels: Vec<El> = Vec::new();
    let mut overlay_labels: Vec<El> = Vec::new();
    let mono_10 = TextStyle::new(10.0, 500.0).mono();
    let mono_11 = TextStyle::new(10.5, 600.0).mono();

    // 1. Price & Time Grid (configurable Both / Horizontal / Vertical / Off + Grid Opacity)
    let grid_mode = s.workspace.indicators.grid_mode;
    let grid_op = s.workspace.indicators.grid_opacity.clamp(0.15, 1.50);
    let draw_h_grid = matches!(
        grid_mode,
        omacharts_core::indicators::GridMode::Both
            | omacharts_core::indicators::GridMode::Horizontal
    );
    let draw_v_grid = matches!(
        grid_mode,
        omacharts_core::indicators::GridMode::Both | omacharts_core::indicators::GridMode::Vertical
    );
    let h_grid_col = t.grid.alpha((0.78 * grid_op).clamp(0.08, 1.0));
    let v_grid_col = t.grid.alpha((0.62 * grid_op).clamp(0.06, 0.95));

    let full_p_min = xf.y_to_price(plot_h);
    let full_p_max = xf.y_to_price(0.0);
    let desired_price_ticks = (plot_h / 52.0).clamp(3.0, 14.0) as usize;
    let price_levels = nice_price_ticks(full_p_min, full_p_max, desired_price_ticks);
    for (p_idx, &p) in price_levels.iter().enumerate() {
        let y = xf.price_to_y(p);
        if y < 8.0 || y > plot_h - 8.0 {
            continue;
        }
        if draw_h_grid {
            sh = sh.line([0.0, y], [plot_w, y], 0.75, LineCap::Butt, h_grid_col);
        }
        axis_labels.push(
            text(format_price(p, market.price_decimals))
                .key(format!("p-tick-{p_idx}"))
                .font(mono_10)
                .color(t.text_muted)
                .absolute(plot_w + 6.0, (y - 6.0).max(2.0)),
        );
    }

    // Vertical time grid lines aligned 1:1 with the docked bottom time axis
    if !rt.candles.is_empty() && draw_v_grid {
        let step_bars = nice_bar_step(xf.bar_spacing, 80.0);
        let mut idx = (vis_i0 / step_bars) * step_bars;
        while idx <= vis_i1 && idx < rt.candles.len() {
            let x = xf.idx_to_x(idx as f64);
            if x > 22.0 && x < plot_w - 30.0 {
                sh = sh.line([x, 0.0], [x, plot_h], 0.65, LineCap::Butt, v_grid_col);
            }
            idx += step_bars;
        }
    }

    // Right price-axis separator line
    sh = sh.line([plot_w, 0.0], [plot_w, plot_h], 1.0, LineCap::Butt, t.border);

    // 2. Bottom Volume Histogram
    if s.workspace.indicators.show_volume_bars && !rt.candles.is_empty() {
        let mut max_v = 0.0_f64;
        for c_bar in &rt.candles[vis_i0..=vis_i1] {
            let v = c_bar.global_volume.unwrap_or(c_bar.volume);
            if v > max_v {
                max_v = v;
            }
        }
        if max_v > 0.0 {
            let bar_w = optimal_candlestick_width(xf.bar_spacing as f32).clamp(1.0, 20.0);
            let max_vh = plot_h * 0.14;
            for i in vis_i0..=vis_i1 {
                let b = &rt.candles[i];
                let x = xf.idx_to_x(i as f64);
                if x < -bar_w || x > plot_w + bar_w {
                    continue;
                }
                let v = b.global_volume.unwrap_or(b.volume);
                let vh = ((v / max_v) as f32 * max_vh).max(1.0);
                let col_v = if b.close >= b.open {
                    t.bull.alpha(0.24)
                } else {
                    t.bear.alpha(0.24)
                };
                sh = sh.rect([x - bar_w * 0.5, plot_h - vh, bar_w, vh], col_v);
            }
        }
    }

    // 3. VRVP (TradingView world-anchored, tick-quantized volume profile)
    let mut vrvp_source_badge: Option<String> = None;
    if s.workspace.indicators.vrvp.enabled && !rt.candles.is_empty() {
        let cfg = &s.workspace.indicators.vrvp;
        let (vp_i0, vp_i1) = xf.vrvp_index_range();
        if let Some(vp) = compute_volume_profile_with_layout(
            &rt.candles,
            vp_i0,
            vp_i1,
            cfg.rows_layout,
            cfg.row_count,
            cfg.ticks_per_row,
            cfg.value_area_pct,
            cfg.volume_source,
            market.tick(),
        ) {
            let src_tag = match vp.effective_source {
                EffectiveVolumeSource::Global => "GLB",
                EffectiveVolumeSource::Native => "NAT",
                EffectiveVolumeSource::RangeProxy => "RNG",
            };
            let layout_tag = match cfg.rows_layout {
                VrvpRowsLayout::NumberOfRows => format!("{}", cfg.row_count),
                VrvpRowsLayout::TicksPerRow => format!("{}T", cfg.ticks_per_row),
            };
            vrvp_source_badge = Some(format!("VRVP {layout_tag}·{src_tag}"));
            let max_bar_w = plot_w * (cfg.width_pct.clamp(8.0, 50.0) / 100.0);
            let up_col = t.vrvp_up;
            let dn_col = t.vrvp_down;
            let poc_col = t.poc;
            let va_col = hex_color(&cfg.va_color, t.accent);

            for bin in &vp.bins {
                if bin.total_volume <= 0.0 || vp.max_bin_volume <= 0.0 {
                    continue;
                }
                let raw_y_top = xf.price_to_y(bin.price_high);
                let raw_y_bot = xf.price_to_y(bin.price_low);
                if raw_y_bot <= 0.0 || raw_y_top >= plot_h {
                    continue;
                }
                let y_top = raw_y_top.clamp(0.0, plot_h);
                let y_bot = raw_y_bot.clamp(0.0, plot_h);
                let span_px = (y_bot - y_top).abs();
                let gap = if span_px > 4.5 {
                    0.85
                } else if span_px > 2.2 {
                    0.35
                } else {
                    0.0
                };
                let row_h = (span_px - gap).max(1.0);
                let total_w_px = ((bin.total_volume / vp.max_bin_volume) as f32) * max_bar_w;
                let up_frac = (bin.up_volume / bin.total_volume.max(1e-9)) as f32;
                let up_w = total_w_px * up_frac;
                let dn_w = (total_w_px - up_w).max(0.0);
                let alpha = if bin.in_value_area {
                    cfg.opacity
                } else {
                    cfg.opacity * 0.36
                };

                match cfg.mode {
                    VrvpDisplayMode::UpDown => {
                        if cfg.right_side {
                            let x_start = plot_w - total_w_px;
                            if dn_w > 0.5 {
                                sh = sh.rect([x_start, y_top, dn_w, row_h], dn_col.alpha(alpha));
                            }
                            if up_w > 0.5 {
                                sh = sh.rect([x_start + dn_w, y_top, up_w, row_h], up_col.alpha(alpha));
                            }
                        } else {
                            if up_w > 0.5 {
                                sh = sh.rect([0.0, y_top, up_w, row_h], up_col.alpha(alpha));
                            }
                            if dn_w > 0.5 {
                                sh = sh.rect([up_w, y_top, dn_w, row_h], dn_col.alpha(alpha));
                            }
                        }
                    }
                    VrvpDisplayMode::Total => {
                        let col_tot = t.accent.alpha(alpha);
                        let x0 = if cfg.right_side { plot_w - total_w_px } else { 0.0 };
                        if total_w_px > 0.5 {
                            sh = sh.rect([x0, y_top, total_w_px, row_h], col_tot);
                        }
                    }
                    VrvpDisplayMode::Delta => {
                        let delta = bin.up_volume - bin.down_volume;
                        let delta_w = ((delta.abs() / vp.max_abs_delta) as f32 * max_bar_w).max(0.0);
                        let dcol = if delta >= 0.0 { up_col } else { dn_col }.alpha(alpha);
                        let x0 = if cfg.right_side { plot_w - delta_w } else { 0.0 };
                        if delta_w > 0.5 {
                            sh = sh.rect([x0, y_top, delta_w, row_h], dcol);
                        }
                    }
                }
            }

            if cfg.show_poc {
                let y_poc = xf.price_to_y(vp.poc_price);
                if y_poc >= 0.0 && y_poc <= plot_h {
                    sh = sh.line([0.0, y_poc], [plot_w, y_poc], 1.6, LineCap::Butt, poc_col);
                    if cfg.show_labels {
                        axis_labels.push(
                            el()
                                .key("axis-poc")
                                .absolute(plot_w + 2.0, (y_poc - 8.0).clamp(2.0, plot_h - 17.0))
                                .w((axis_w - 4.0).max(72.0))
                                .px(5.0)
                                .py(1.5)
                                .radius(3.0)
                                .fill(poc_col)
                                .child(
                                    text(format!("POC {}", format_price(vp.poc_price, market.price_decimals)))
                                        .font(TextStyle::new(9.0, 700.0).mono())
                                        .color(contrast_fg(poc_col)),
                                ),
                        );
                    }
                }
            }
            if cfg.show_value_area_lines {
                for (price, tag) in [(vp.vah_price, "VAH"), (vp.val_price, "VAL")] {
                    let y = xf.price_to_y(price);
                    if y >= 0.0 && y <= plot_h {
                        sh = draw_dashed_line(sh, [0.0, y], [plot_w, y], 1.0, 5.0, 4.0, va_col.alpha(0.75));
                        if cfg.show_labels {
                            overlay_labels.push(
                                text(tag)
                                    .key(format!("ov-{tag}"))
                                    .font(TextStyle::new(9.0, 600.0).mono())
                                    .color(va_col)
                                    .absolute(plot_w - 30.0, (y - 12.0).max(2.0)),
                            );
                        }
                    }
                }
            }
        }
    }

    // 3b. Cloud & Channel Overlays behind candles (Ichimoku Cloud, Bollinger Bands, Keltner Channels)
    let pad_lo = vis_i0.saturating_sub(2);
    let pad_hi = (vis_i1 + 2).min(rt.candles.len().saturating_sub(1));
    let stroke_price_series = |mut s_sh: Shape,
                               vals: &[Option<f64>],
                               i0: usize,
                               i1: usize,
                               w: f32,
                               col_l: Color,
                               dashed: bool|
     -> Shape {
        if vals.is_empty() || i0 > i1 {
            return s_sh;
        }
        let end = i1.min(vals.len() - 1);
        let mut pts: Vec<[f32; 2]> = Vec::new();
        for (i, slot) in vals.iter().enumerate().take(end + 1).skip(i0) {
            if let Some(v) = slot.filter(|x| x.is_finite()) {
                let x = xf.idx_to_x(i as f64);
                let y = xf.price_to_y(v);
                if x >= -24.0 && x <= plot_w + 24.0 {
                    pts.push([x.clamp(0.0, plot_w), y.clamp(0.0, plot_h)]);
                }
            } else if pts.len() >= 2 {
                if dashed {
                    for seg in pts.windows(2) {
                        s_sh = draw_dashed_line(s_sh, seg[0], seg[1], w, 4.0, 3.0, col_l);
                    }
                } else {
                    s_sh = s_sh.stroke(std::mem::take(&mut pts), w, col_l);
                }
                pts.clear();
            } else {
                pts.clear();
            }
        }
        if pts.len() >= 2 {
            if dashed {
                for seg in pts.windows(2) {
                    s_sh = draw_dashed_line(s_sh, seg[0], seg[1], w, 4.0, 3.0, col_l);
                }
            } else {
                s_sh = s_sh.stroke(pts, w, col_l);
            }
        }
        s_sh
    };

    if s.workspace.indicators.ichimoku.enabled && !rt.ichimoku.span_a.is_empty() {
        let ichi = &rt.ichimoku;
        let max_kumo = (xf.right_edge.ceil().max(0.0) as usize + 2)
            .min(ichi.span_a.len().saturating_sub(1));
        for i in pad_lo..max_kumo {
            if let (Some(a0), Some(b0), Some(a1), Some(b1)) = (
                ichi.span_a[i],
                ichi.span_b[i],
                ichi.span_a[i + 1],
                ichi.span_b[i + 1],
            ) {
                let x0 = xf.idx_to_x(i as f64).clamp(0.0, plot_w);
                let x1 = xf.idx_to_x((i + 1) as f64).clamp(0.0, plot_w);
                if x1 > x0 {
                    let ya0 = xf.price_to_y(a0).clamp(0.0, plot_h);
                    let yb0 = xf.price_to_y(b0).clamp(0.0, plot_h);
                    let ya1 = xf.price_to_y(a1).clamp(0.0, plot_h);
                    let yb1 = xf.price_to_y(b1).clamp(0.0, plot_h);
                    let kcol = if (a0 + a1) >= (b0 + b1) {
                        t.bull.alpha(0.14)
                    } else {
                        t.bear.alpha(0.14)
                    };
                    sh = sh.fill(vec![[x0, ya0], [x1, ya1], [x1, yb1], [x0, yb0]], kcol);
                }
            }
        }
        sh = stroke_price_series(sh, &ichi.span_a, pad_lo, max_kumo, 0.9, t.bull.alpha(0.6), false);
        sh = stroke_price_series(sh, &ichi.span_b, pad_lo, max_kumo, 0.9, t.bear.alpha(0.6), false);
        sh = stroke_price_series(sh, &ichi.tenkan, pad_lo, pad_hi, 1.3, c("#38BDF8"), false);
        sh = stroke_price_series(sh, &ichi.kijun, pad_lo, pad_hi, 1.3, c("#FB7185"), false);
        sh = stroke_price_series(sh, &ichi.chikou, pad_lo, pad_hi, 1.1, c("#4ADE80").alpha(0.75), false);
    }

    if s.workspace.indicators.bollinger.enabled && !rt.bollinger.upper.is_empty() {
        let bb = &rt.bollinger;
        let bcol = hex_color(&s.workspace.indicators.bollinger.color, t.accent);
        for i in pad_lo..pad_hi {
            if let (Some(u0), Some(l0), Some(u1), Some(l1)) = (
                bb.upper[i],
                bb.lower[i],
                bb.upper[i + 1],
                bb.lower[i + 1],
            ) {
                let x0 = xf.idx_to_x(i as f64).clamp(0.0, plot_w);
                let x1 = xf.idx_to_x((i + 1) as f64).clamp(0.0, plot_w);
                if x1 > x0 {
                    sh = sh.fill(
                        vec![
                            [x0, xf.price_to_y(u0).clamp(0.0, plot_h)],
                            [x1, xf.price_to_y(u1).clamp(0.0, plot_h)],
                            [x1, xf.price_to_y(l1).clamp(0.0, plot_h)],
                            [x0, xf.price_to_y(l0).clamp(0.0, plot_h)],
                        ],
                        bcol.alpha(0.09),
                    );
                }
            }
        }
        sh = stroke_price_series(sh, &bb.upper, pad_lo, pad_hi, 1.2, bcol.alpha(0.85), false);
        sh = stroke_price_series(sh, &bb.basis, pad_lo, pad_hi, 1.1, bcol.alpha(0.65), true);
        sh = stroke_price_series(sh, &bb.lower, pad_lo, pad_hi, 1.2, bcol.alpha(0.85), false);
    }

    if s.workspace.indicators.keltner.enabled && !rt.keltner.upper.is_empty() {
        let kc = &rt.keltner;
        let kcol = hex_color(&s.workspace.indicators.keltner.color, c("#38BDF8"));
        sh = stroke_price_series(sh, &kc.upper, pad_lo, pad_hi, 1.1, kcol.alpha(0.75), false);
        sh = stroke_price_series(sh, &kc.basis, pad_lo, pad_hi, 1.0, kcol.alpha(0.55), true);
        sh = stroke_price_series(sh, &kc.lower, pad_lo, pad_hi, 1.1, kcol.alpha(0.75), false);
    }

    // 4. Price Series (Candles, Heikin Ashi, Hollow Candles, or Close Line)
    if !display_bars.is_empty() {
        match tile.candle_style {
            CandleStyle::Line => {
                let mut pts: Vec<[f32; 2]> = Vec::new();
                for i in vis_i0..=vis_i1 {
                    let x = xf.idx_to_x(i as f64).clamp(0.0, plot_w);
                    let y = xf.price_to_y(display_bars[i].close).clamp(0.0, plot_h);
                    pts.push([x, y]);
                }
                if pts.len() >= 2 {
                    let mut poly = Vec::with_capacity(pts.len() + 2);
                    poly.push([pts[0][0], plot_h]);
                    poly.extend(pts.iter().copied());
                    poly.push([pts[pts.len() - 1][0], plot_h]);
                    sh = sh.fill(poly, t.accent.alpha(if t.is_light { 0.14 } else { 0.18 }));
                    sh = sh.stroke(pts, 2.0, t.accent);
                }
            }
            CandleStyle::Candles | CandleStyle::HeikinAshi | CandleStyle::Hollow => {
                let bs = xf.bar_spacing as f32;
                let body_w = optimal_candlestick_width(bs);
                let wick_w = if bs < 6.0 {
                    1.0
                } else if bs < 14.0 {
                    1.2
                } else {
                    1.5
                };
                let hollow = tile.candle_style == CandleStyle::Hollow;

                for i in vis_i0..=vis_i1 {
                    let b = &display_bars[i];
                    let x = xf.idx_to_x(i as f64);
                    if x < -body_w || x > plot_w + body_w {
                        continue;
                    }
                    let y_hi = xf.price_to_y(b.high);
                    let y_lo = xf.price_to_y(b.low);
                    let y_op = xf.price_to_y(b.open);
                    let y_cl = xf.price_to_y(b.close);
                    let bull = b.close >= b.open;
                    let col_c = if bull { t.bull } else { t.bear };

                    sh = sh.line([x, y_hi], [x, y_lo], wick_w, LineCap::Butt, col_c);
                    let top = y_op.min(y_cl);
                    let h = (y_op - y_cl).abs().max(1.4);
                    let x0 = x - body_w * 0.5;
                    if hollow && bull && body_w >= 3.0 && h >= 3.0 {
                        sh = sh.rect([x0, top, body_w, h], t.bg);
                        sh = sh.stroke_with(
                            vec![[x0, top], [x0 + body_w, top], [x0 + body_w, top + h], [x0, top + h]],
                            true,
                            1.2,
                            LineCap::Butt,
                            col_c,
                        );
                    } else {
                        sh = sh.rect([x0, top, body_w, h], col_c);
                    }
                }
            }
        }
    }

    // Resolve hovered bar index up-front so HUD OHLC & EMA readouts stay synchronized
    let hovered_bar_idx: Option<usize> = rt.hover_main.and_then(|[hx, _]| {
        if hx >= 0.0 && hx <= plot_w && !rt.candles.is_empty() {
            let idx = xf.x_to_idx(hx).round() as isize;
            if idx >= 0 && (idx as usize) < rt.candles.len() {
                Some(idx as usize)
            } else {
                None
            }
        } else {
            None
        }
    });

    // 5. EMAs (Default 50 Red & 200 White + right-axis colored tags!)
    let mut ema_hud_items: Vec<(String, String, Color, &'static str)> = Vec::new();
    for (ema_cfg, values) in &rt.ema_series {
        if !ema_cfg.visible || values.len() != rt.candles.len() {
            continue;
        }
        let mut col_ema = hex_color(&ema_cfg.color, Color::WHITE);
        // On Light Mode, invert pure-white EMAs (e.g. 200 EMA) to deep ink so they stay razor-sharp!
        if t.is_light && col_ema.luminance() > 0.78 {
            col_ema = c("#131722");
        }
        let mut pts: Vec<[f32; 2]> = Vec::new();
        for i in pad_lo..=pad_hi {
            if let Some(v) = values[i] {
                let x = xf.idx_to_x(i as f64);
                let y = xf.price_to_y(v);
                if x >= -20.0 && x <= plot_w + 20.0 {
                    pts.push([x.clamp(0.0, plot_w), y.clamp(0.0, plot_h)]);
                }
            } else if pts.len() >= 2 {
                sh = sh.stroke(std::mem::take(&mut pts), ema_cfg.line_width, col_ema);
            } else {
                pts.clear();
            }
        }
        if pts.len() >= 2 {
            sh = sh.stroke(pts, ema_cfg.line_width, col_ema);
        }
        let hud_v = hovered_bar_idx
            .and_then(|idx| values.get(idx).copied().flatten())
            .or_else(|| values.last().copied().flatten());
        if let Some(v) = hud_v {
            ema_hud_items.push((
                ema_cfg.id.clone(),
                format!("EMA{} {}", ema_cfg.period, format_price(v, market.price_decimals)),
                col_ema,
                "ema",
            ));
        }
        if let Some(Some(last_v)) = values.last() {
            if s.workspace.indicators.show_ema_axis_labels {
                let y = xf.price_to_y(*last_v);
                if y >= 4.0 && y <= plot_h - 4.0 {
                    let fg = if col_ema.luminance() > 0.55 {
                        c("#0B0E14")
                    } else {
                        Color::WHITE
                    };
                    axis_labels.push(
                        el()
                            .key(format!("axis-ema-{}", ema_cfg.id))
                            .absolute(plot_w + 2.0, (y - 8.0).clamp(2.0, plot_h - 17.0))
                            .px(4.0)
                            .py(1.0)
                            .radius(3.0)
                            .fill(col_ema)
                            .child(
                                text(format_price(*last_v, market.price_decimals))
                                    .font(TextStyle::new(9.5, 700.0).mono())
                                    .color(fg),
                            ),
                    );
                }
            }
        }
    }

    // 5b. SMAs + Session VWAP (+ bands) + Supertrend + Parabolic SAR + VMC Price Mirror + Spot Index Line
    for (sma_cfg, values) in &rt.sma_series {
        if !sma_cfg.visible || values.len() != rt.candles.len() {
            continue;
        }
        let col_sma = hex_color(&sma_cfg.color, c("#F59E0B"));
        sh = stroke_price_series(sh, values, pad_lo, pad_hi, sma_cfg.line_width, col_sma, false);
        let hud_v = hovered_bar_idx
            .and_then(|idx| values.get(idx).copied().flatten())
            .or_else(|| values.last().copied().flatten());
        if let Some(v) = hud_v {
            ema_hud_items.push((
                format!("sma-{}", sma_cfg.id),
                format!("SMA{} {}", sma_cfg.period, format_price(v, market.price_decimals)),
                col_sma,
                "sma",
            ));
        }
    }

    if s.workspace.indicators.vwap.enabled && rt.vwap.vwap.len() == rt.candles.len() {
        let vcol = hex_color(&s.workspace.indicators.vwap.color, c("#F59E0B"));
        // Break line cleanly across UTC midnight session resets
        let mut pts: Vec<[f32; 2]> = Vec::new();
        let mut prev_day: i64 = i64::MIN;
        for i in pad_lo..=pad_hi {
            let day = rt.candles[i].time.div_euclid(86_400);
            if day != prev_day && pts.len() >= 2 {
                sh = sh.stroke(std::mem::take(&mut pts), 1.65, vcol);
            } else if day != prev_day {
                pts.clear();
            }
            prev_day = day;
            if let Some(v) = rt.vwap.vwap[i] {
                let x = xf.idx_to_x(i as f64);
                if x >= -20.0 && x <= plot_w + 20.0 {
                    pts.push([x.clamp(0.0, plot_w), xf.price_to_y(v).clamp(0.0, plot_h)]);
                }
            }
        }
        if pts.len() >= 2 {
            sh = sh.stroke(pts, 1.65, vcol);
        }
        if s.workspace.indicators.vwap.show_bands {
            sh = stroke_price_series(sh, &rt.vwap.upper_1, pad_lo, pad_hi, 0.9, vcol.alpha(0.55), true);
            sh = stroke_price_series(sh, &rt.vwap.lower_1, pad_lo, pad_hi, 0.9, vcol.alpha(0.55), true);
            sh = stroke_price_series(sh, &rt.vwap.upper_2, pad_lo, pad_hi, 0.75, vcol.alpha(0.32), true);
            sh = stroke_price_series(sh, &rt.vwap.lower_2, pad_lo, pad_hi, 0.75, vcol.alpha(0.32), true);
        }
        let hud_v = hovered_bar_idx
            .and_then(|idx| rt.vwap.vwap.get(idx).copied().flatten())
            .or_else(|| rt.vwap.vwap.last().copied().flatten());
        if let Some(v) = hud_v {
            ema_hud_items.push((
                "vwap".into(),
                format!("VWAP {}", format_price(v, market.price_decimals)),
                vcol,
                "vwap",
            ));
        }
        if let Some(Some(lv)) = rt.vwap.vwap.last() {
            let y = xf.price_to_y(*lv);
            if y >= 4.0 && y <= plot_h - 4.0 {
                axis_labels.push(
                    el()
                        .key("axis-vwap")
                        .absolute(plot_w + 2.0, (y - 8.0).clamp(2.0, plot_h - 17.0))
                        .px(4.0)
                        .py(1.0)
                        .radius(3.0)
                        .fill(vcol)
                        .child(
                            text(format_price(*lv, market.price_decimals))
                                .font(TextStyle::new(9.5, 700.0).mono())
                                .color(contrast_fg(vcol)),
                        ),
                );
            }
        }
    }

    if s.workspace.indicators.supertrend.enabled && rt.supertrend.line.len() == rt.candles.len() {
        let st_r = &rt.supertrend;
        for i in pad_lo..pad_hi {
            if let (Some(v0), Some(v1)) = (st_r.line[i], st_r.line[i + 1])
                && st_r.bullish[i] == st_r.bullish[i + 1]
            {
                let x0 = xf.idx_to_x(i as f64).clamp(0.0, plot_w);
                let x1 = xf.idx_to_x((i + 1) as f64).clamp(0.0, plot_w);
                let y0 = xf.price_to_y(v0).clamp(0.0, plot_h);
                let y1 = xf.price_to_y(v1).clamp(0.0, plot_h);
                let scol = if st_r.bullish[i] { t.bull } else { t.bear };
                let mid0 = xf.price_to_y((rt.candles[i].open + rt.candles[i].close) * 0.5).clamp(0.0, plot_h);
                let mid1 = xf.price_to_y((rt.candles[i + 1].open + rt.candles[i + 1].close) * 0.5).clamp(0.0, plot_h);
                sh = sh.fill(vec![[x0, mid0], [x1, mid1], [x1, y1], [x0, y0]], scol.alpha(0.08));
                sh = sh.line([x0, y0], [x1, y1], 1.8, LineCap::Round, scol);
            }
            if let Some(is_buy) = st_r.flip[i]
                && let Some(v) = st_r.line[i]
            {
                let x = xf.idx_to_x(i as f64);
                let y = xf.price_to_y(v);
                if x >= 2.0 && x <= plot_w - 2.0 && y >= 2.0 && y <= plot_h - 2.0 {
                    sh = draw_dot(sh, x, y, 4.0, if is_buy { t.bull } else { t.bear }, t.bg);
                }
            }
        }
        let hud_st = hovered_bar_idx
            .and_then(|idx| st_r.line.get(idx).copied().flatten().map(|v| (v, st_r.bullish[idx])))
            .or_else(|| st_r.line.last().copied().flatten().map(|v| (v, *st_r.bullish.last().unwrap_or(&true))));
        if let Some((v, bull)) = hud_st {
            ema_hud_items.push((
                "supertrend".into(),
                format!("ST {}", format_price(v, market.price_decimals)),
                if bull { t.bull } else { t.bear },
                "supertrend",
            ));
        }
    }

    if s.workspace.indicators.bollinger.enabled {
        let bb = &s.workspace.indicators.bollinger;
        ema_hud_items.push((
            "bb".into(),
            format!("BB({},{:.1})", bb.period, bb.mult),
            hex_color(&bb.color, t.accent),
            "bollinger",
        ));
    }
    if s.workspace.indicators.ichimoku.enabled {
        ema_hud_items.push(("ichimoku".into(), "Ichimoku".into(), c("#38BDF8"), "ichimoku"));
    }
    if s.workspace.indicators.psar.enabled {
        ema_hud_items.push(("psar".into(), "PSAR".into(), t.bull, "psar"));
    }
    if s.workspace.indicators.keltner.enabled {
        let kc = &s.workspace.indicators.keltner;
        ema_hud_items.push((
            "kc".into(),
            format!("KC({},{:.1})", kc.ema_period, kc.mult),
            hex_color(&kc.color, c("#38BDF8")),
            "keltner",
        ));
    }

    if s.workspace.indicators.psar.enabled && rt.psar.len() == rt.candles.len() {
        for i in pad_lo..=pad_hi {
            if let Some((p, up)) = rt.psar[i] {
                let x = xf.idx_to_x(i as f64);
                let y = xf.price_to_y(p);
                if x >= 1.0 && x <= plot_w - 1.0 && y >= 1.0 && y <= plot_h - 1.0 {
                    sh = draw_dot(sh, x, y, 2.0, if up { t.bull } else { t.bear }, t.bg);
                }
            }
        }
    }

    if s.workspace.indicators.vmc.enabled && s.workspace.indicators.vmc.show_price_divs {
        for div in &rt.vmc.divergences {
            if div.end_index < pad_lo || div.start_index > pad_hi {
                continue;
            }
            if let (Some(c1), Some(c2)) = (rt.candles.get(div.start_index), rt.candles.get(div.end_index)) {
                let is_bull = matches!(div.kind, DivKind::Bull | DivKind::HiddenBull);
                let x1 = xf.idx_to_x(div.start_index as f64).clamp(0.0, plot_w);
                let x2 = xf.idx_to_x(div.end_index as f64).clamp(0.0, plot_w);
                let y1 = xf.price_to_y(if is_bull { c1.low } else { c1.high }).clamp(0.0, plot_h);
                let y2 = xf.price_to_y(if is_bull { c2.low } else { c2.high }).clamp(0.0, plot_h);
                let col_d = if is_bull { t.bull } else { t.bear };
                sh = draw_dashed_line(sh, [x1, y1], [x2, y2], 1.5, 4.0, 3.0, col_d);
            }
        }
    }

    if s.workspace.indicators.show_index_line
        && let Some(snap) = s.tickers.get(&tile.market_key)
        && let Some(idx_p) = snap.index_price
        && idx_p > 0.0
    {
        let yi = xf.price_to_y(idx_p);
        if yi >= 0.0 && yi <= plot_h {
            let icol = c("#C084FC");
            sh = draw_dashed_line(sh, [0.0, yi], [plot_w, yi], 1.0, 2.0, 3.0, icol.alpha(0.8));
            axis_labels.push(
                el()
                    .key("axis-index-price")
                    .absolute(plot_w + 2.0, (yi - 8.0).clamp(2.0, plot_h - 17.0))
                    .px(4.0)
                    .py(1.0)
                    .radius(3.0)
                    .fill(icol)
                    .child(
                        text(format!("IDX {}", format_price(idx_p, market.price_decimals)))
                            .font(TextStyle::new(9.0, 700.0).mono())
                            .color(contrast_fg(icol)),
                    ),
            );
        }
    }

    // 6. Live Price Line & Right-Axis Pill (with TradingView per-timeframe Candle Countdown Timer!)
    if let Some(last) = rt.candles.last() {
        let y_last = xf.price_to_y(last.close);
        let lp_col = if last.close >= last.open { t.bull } else { t.bear };
        if y_last >= 0.0 && y_last <= plot_h {
            sh = draw_dashed_line(sh, [0.0, y_last], [plot_w, y_last], 0.9, 4.0, 4.0, lp_col.alpha(0.75));
            let countdown = if s.workspace.indicators.show_countdown {
                candle_countdown_label(
                    last.time,
                    &tile.timeframe,
                    xf.bar_step_sec,
                    market.provider,
                    s.demo_mode,
                )
            } else {
                None
            };
            let pill_h = if countdown.is_some() { 31.0 } else { 19.0 };
            let lp_ink = contrast_fg(lp_col);
            let mut price_col = col()
                .gap(1.0)
                .child(
                    text(format_price(last.close, market.price_decimals))
                        .font(mono_11)
                        .color(lp_ink),
                );
            if let Some(cd) = countdown {
                price_col = price_col.child(
                    text(cd)
                        .key("axis-candle-countdown")
                        .font(TextStyle::new(9.5, 600.0).mono())
                        .color(lp_ink.alpha(0.92)),
                );
            }
            axis_labels.push(
                el()
                    .key("axis-last-price")
                    .instant_changes()
                    .motion(Spring::NONE)
                    .absolute(
                        plot_w + 2.0,
                        (y_last - pill_h * 0.5).clamp(2.0, (plot_h - pill_h - 1.0).max(2.0)),
                    )
                    .w((axis_w - 4.0).max(72.0))
                    .px(5.0)
                    .py(2.0)
                    .radius(3.0)
                    .fill(lp_col)
                    .child(price_col),
            );
        }
    }

    // 7. Persisted Drawings + Draft Preview (honors Hide All Drawings toggle)
    if !s.hide_all_drawings {
        for d in &rt.drawings {
            if !d.visible || d.deleted {
                continue;
            }
            let selected = s.selected_drawing_id.as_deref() == Some(d.id.as_str());
            sh = render_drawing(
                sh,
                d,
                &rt.candles,
                &xf,
                market,
                t,
                selected,
                &mut overlay_labels,
                &mut axis_labels,
            );
        }
    }

    // 7b. Armed Price & Drawing Alarm Indicators on the Chart
    let now_sec_al = chrono::Utc::now().timestamp();
    let amber_col = if t.is_light { c("#B45309") } else { c("#F59E0B") };
    let mut al_slot = 0usize;
    for alert in &s.alerts {
        if alert.deleted
            || !alert.enabled
            || alert.effective_status() != AlertStatus::Active
            || alert.market_key != tile.market_key
        {
            continue;
        }
        match alert.effective_target() {
            AlertTarget::Price { price, .. } => {
                let y = xf.price_to_y(price);
                if y >= 0.0 && y <= plot_h {
                    sh = draw_dashed_line(sh, [0.0, y], [plot_w, y], 1.15, 5.0, 4.0, amber_col.alpha(0.88));
                    let lbl = if !alert.name.trim().is_empty() {
                        format!("ALM · {}", alert.name)
                    } else {
                        "ALARM".into()
                    };
                    overlay_labels.push(
                        text(lbl)
                            .key(format!("al-ov-{al_slot}"))
                            .font(TextStyle::new(9.0, 700.0).mono())
                            .color(amber_col)
                            .absolute(8.0, (y - 13.0).clamp(2.0, (plot_h - 14.0).max(2.0))),
                    );
                    axis_labels.push(
                        el()
                            .key(format!("al-ax-{al_slot}"))
                            .absolute(plot_w + 2.0, (y - 8.0).clamp(2.0, (plot_h - 17.0).max(2.0)))
                            .w((axis_w - 4.0).max(72.0))
                            .px(5.0)
                            .py(1.5)
                            .radius(3.0)
                            .fill(amber_col)
                            .child(
                                text(format_price(price, market.price_decimals))
                                    .font(TextStyle::new(9.0, 700.0).mono())
                                    .color(c("#111116")),
                            ),
                    );
                    al_slot += 1;
                }
            }
            AlertTarget::Drawing {
                drawing_id,
                sub_target,
                fib_ratio,
                ..
            } => {
                if let Some(drw) = rt.drawings.iter().find(|d| d.id == drawing_id && !d.deleted && d.visible)
                    && let Some(line_p) = resolve_drawing_target_price(drw, sub_target, now_sec_al, fib_ratio)
                {
                    let y = xf.price_to_y(line_p);
                    if y >= 2.0 && y <= plot_h - 2.0 {
                        let x_dot = (plot_w - 14.0).max(8.0);
                        sh = draw_dot(sh, x_dot, y, 4.2, amber_col, t.bg);
                        al_slot += 1;
                    }
                }
            }
            _ => {}
        }
    }

    if s.draft_tile_id.as_deref() == Some(tile.id.as_str())
        && !s.draft_points.is_empty()
        && let Some([hx, hy]) = rt.hover_main
    {
        let preview_pt = xf.snap_point(display_bars, hx, hy, s.magnet);
        if let Some(draft) = build_draft_drawing(
            &tile.market_key,
            s.active_tool,
            &s.draft_points,
            preview_pt,
            &t.accent_hex,
            xf.bar_step_sec,
        ) {
            sh = render_drawing(
                sh,
                &draft,
                &rt.candles,
                &xf,
                market,
                t,
                true,
                &mut overlay_labels,
                &mut axis_labels,
            );
        }
    }

    // 8. Crosshair + Hover Pills (keyed + zero motion so moving on/off never animates or shifts siblings!)
    let hud_candle = hovered_bar_idx
        .and_then(|idx| rt.candles.get(idx))
        .or_else(|| rt.candles.last());
    if let Some([hx, hy]) = rt.hover_main
        && hx >= 0.0
        && hx <= plot_w
    {
        sh = draw_dashed_line(sh, [hx, 0.0], [hx, plot_h], 0.8, 3.0, 3.0, t.crosshair.alpha(0.7));

        if hy >= 0.0 && hy <= plot_h {
            sh = draw_dashed_line(sh, [0.0, hy], [plot_w, hy], 0.8, 3.0, 3.0, t.crosshair.alpha(0.7));
            let hp = xf.y_to_price(hy);
            axis_labels.push(
                el()
                    .key("xhair-price")
                    .instant_changes()
                    .motion(Spring::NONE)
                    .absolute(plot_w + 2.0, (hy - 9.0).clamp(2.0, plot_h - 19.0))
                    .w((axis_w - 4.0).max(72.0))
                    .px(5.0)
                    .py(2.0)
                    .radius(3.0)
                    .fill(t.elevated)
                    .border(1.0, t.border_strong)
                    .child(
                        text(format_price(hp, market.price_decimals))
                            .font(mono_10)
                            .color(t.text),
                    ),
            );
        }
    }

    // 9. Top-left HUD (Clean borderless TradingView floating legend)
    let mut title_row = row()
        .key("hud-title-row")
        .gap(6.0)
        .center_y()
        .child(crate::icons::asset_brand_el(
            &market.base_asset,
            s.logo_image_for(&market.base_asset),
            hex_color(&market.badge_color, t.accent),
            16.0,
        ))
        .child(
            text(format!(
                "{} · {} · {}",
                market.symbol,
                tile.timeframe,
                market.provider.display_name()
            ))
            .key("hud-asset-title")
            .font(TextStyle::new(11.5, 700.0))
            .color(t.text),
        );
    if tile.candle_style != CandleStyle::Candles {
        title_row = title_row.child(
            text(tile.candle_style.short_label())
                .key("hud-style-badge")
                .font(TextStyle::new(9.5, 600.0).mono())
                .color(t.accent),
        );
    }
    if let Some(badge) = vrvp_source_badge {
        title_row = title_row.child(
            el()
                .key("hud-vrvp-badge")
                .px(4.0)
                .py(1.0)
                .radius(3.0)
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(text(badge).font(TextStyle::new(9.5, 600.0).mono()).color(t.text_muted))
                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.open_indicators_modal(Some("vrvp"));
                }),
        );
    }
    if rt.loading_older {
        title_row = title_row.child(
            el()
                .key("hud-hist-loading")
                .px(5.0)
                .py(1.0)
                .radius(3.0)
                .fill(t.accent_soft)
                .border(0.5, t.accent.alpha(0.5))
                .child(
                    text("Loading older…")
                        .font(TextStyle::new(9.0, 600.0).mono())
                        .color(t.accent),
                ),
        );
    } else if rt.candles.len() > 1500 {
        title_row = title_row.child(
            el()
                .key("hud-hist-count")
                .px(5.0)
                .py(1.0)
                .radius(3.0)
                .fill(t.surface_alt)
                .border(0.5, t.border)
                .child(
                    text(format!("{} bars", rt.candles.len()))
                        .font(TextStyle::new(9.0, 600.0).mono())
                        .color(t.text_dim),
                ),
        );
    }

    let ohlc_row = if let Some(b) = hud_candle {
        let dec = market.price_decimals;
        let chg_col = if b.close >= b.open { t.bull } else { t.bear };
        let pct = if b.open > 0.0 {
            ((b.close - b.open) / b.open) * 100.0
        } else {
            0.0
        };
        let kv = |k: &'static str, v: String| {
            row()
                .gap(2.5)
                .center_y()
                .child(text(k).font(TextStyle::new(10.0, 600.0)).color(t.text_dim))
                .child(text(v).font(TextStyle::new(10.5, 600.0).mono()).color(chg_col))
        };
        row()
            .key("hud-ohlc-row")
            .gap(7.0)
            .center_y()
            .child(kv("O", format_price(b.open, dec)))
            .child(kv("H", format_price(b.high, dec)))
            .child(kv("L", format_price(b.low, dec)))
            .child(kv("C", format_price(b.close, dec)))
            .child(
                el()
                    .key("hud-ohlc-text")
                    .px(4.5)
                    .py(1.0)
                    .radius(3.0)
                    .fill(chg_col.alpha(if t.is_light { 0.13 } else { 0.18 }))
                    .child(
                        text(format!("{pct:+.2}%"))
                            .font(TextStyle::new(9.5, 700.0).mono())
                            .color(chg_col),
                    ),
            )
    } else {
        row().key("hud-ohlc-row")
    };

    let mut ema_line = row()
        .key("hud-ema-row")
        .gap(5.0)
        .center_y()
        .flex_wrap();
    for (eid, lbl, col_e, cfg_id) in ema_hud_items {
        ema_line = ema_line.child(
            row()
                .key(format!("hud-ema-{eid}"))
                .px(4.0)
                .py(1.0)
                .gap(3.0)
                .center_y()
                .radius(3.0)
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(
                    text(lbl)
                        .font(TextStyle::new(10.0, 600.0).mono())
                        .color(col_e),
                )
                .child(icon_gear(t.text_dim))
                .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.open_indicators_modal(Some(cfg_id));
                }),
        );
    }

    let hud_box = col()
        .key(format!("chart-hud-{}", tile.id))
        .instant_changes()
        .motion(Spring::NONE)
        .absolute(10.0, 6.0)
        .max_w((plot_w - 24.0).max(200.0))
        .px(8.0)
        .py(5.0)
        .gap(2.5)
        .radius(6.0)
        .fill(t.bg.alpha(if t.is_light { 0.84 } else { 0.76 }))
        .backdrop_blur(8.0)
        .border(0.5, t.border.alpha(0.55))
        .child(title_row)
        .child(ohlc_row)
        .child(ema_line);

    let tid_layout = tile.id.clone();
    let tid_move = tile.id.clone();
    let tid_hover = tile.id.clone();
    let tid_wheel = tile.id.clone();
    let tid_mag = tile.id.clone();
    let tid_drag = tile.id.clone();
    let tid_dbl = tile.id.clone();
    let tid_sec = tile.id.clone();

    let tid_paxis_drag = tile.id.clone();
    let tid_paxis_dbl = tile.id.clone();
    let tid_paxis_wheel = tile.id.clone();

    // TradingView Right Price Axis interactive scale zone (`Cursor::ResizeNs`, drag up/down to scale, double-click resets auto-scale)
    let price_axis_hit = el()
        .key(format!("price-axis-hit-{}", tile.id))
        .instant_changes()
        .motion(Spring::NONE)
        .absolute(plot_w, 0.0)
        .size(axis_w, plot_h)
        .hit()
        .cursor(Cursor::ResizeNs)
        .on_drag(move |st: &mut AppState, d: &mut Drag, tx: &mut Tx| {
            tx.instant();
            handle_price_axis_drag(st, &tid_paxis_drag, d, plot_h);
        })
        .on_double_press_tx(move |st: &mut AppState, tx: &mut Tx| {
            tx.instant();
            if let Some(r) = st.runtimes.get_mut(&tid_paxis_dbl) {
                r.auto_scale = true;
                r.manual_price_range = None;
            }
        })
        .on_wheel(move |st: &mut AppState, ev: WheelEvent, tx: &mut Tx| {
            tx.instant();
            let ratio = if ev.dy > 0.0 { 1.12 } else { 0.89 };
            handle_price_axis_wheel(st, &tid_paxis_wheel, ratio, plot_h);
            true
        });

    let mut pane = el()
        .key(format!("main-pane-{}", tile.id))
        .instant_changes()
        .motion(Spring::NONE)
        .w_full()
        .grow(pane_grow)
        .shrink()
        .min_h(90.0)
        .fill(t.bg)
        .clip_soft(0.0)
        .cursor(Cursor::Crosshair)
        .on_layout_tx(move |st: &mut AppState, rect: [f32; 4], tx: &mut Tx| {
            if let Some(r) = st.runtimes.get_mut(&tid_layout)
                && ((r.main_size[0] - rect[2]).abs() > 0.5 || (r.main_size[1] - rect[3]).abs() > 0.5)
            {
                tx.instant();
                r.main_size = [rect[2], rect[3]];
            }
        })
        .on_pointer_move_local(move |st: &mut AppState, p: PointerEvent, tx: &mut Tx| {
            tx.instant();
            if let Some(r) = st.runtimes.get_mut(&tid_move) {
                r.hover_main = Some([p.x, p.y]);
            }
        })
        .on_hover_change(move |st: &mut AppState, inside: bool, tx: &mut Tx| {
            tx.instant();
            if !inside && let Some(r) = st.runtimes.get_mut(&tid_hover) {
                r.hover_main = None;
            }
        })
        .on_wheel(move |st: &mut AppState, ev: WheelEvent, tx: &mut Tx| {
            tx.instant();
            handle_chart_wheel(st, &tid_wheel, ev);
            true
        })
        .on_magnify(move |st: &mut AppState, ev, tx: &mut Tx| {
            tx.instant();
            handle_chart_zoom(st, &tid_mag, ev.x, (1.0 + ev.delta as f64).clamp(0.75, 1.35));
            true
        })
        .on_drag(move |st: &mut AppState, d: &mut Drag, tx: &mut Tx| {
            tx.instant();
            handle_chart_drag(st, &tid_drag, d, tx);
        })
        .on_double_press_tx(move |st: &mut AppState, tx: &mut Tx| {
            tx.instant();
            // Double-clicking a selected Text annotation opens inline edit modal (TradingView UX!)
            if let Some(sel_id) = st.selected_drawing_id.clone()
                && let Some(r) = st.runtimes.get(&tid_dbl)
                && let Some(drw) = r.drawings.iter().find(|x| x.id == sel_id && !x.deleted)
                && let DrawingGeometry::Text { text: ref body, .. } = drw.geometry
            {
                st.text_note_input = TextEdit::new(body.clone());
                st.modal = crate::state::ActiveModal::EditTextNote {
                    tile_id: tid_dbl.clone(),
                    drawing_id: sel_id,
                };
                tx.focus("input-text-note", false);
                return;
            }
            if let Some(r) = st.runtimes.get_mut(&tid_dbl) {
                fit_tile_viewport(r);
            }
        })
        .on_secondary_press_local(move |st: &mut AppState, p: PointerEvent, tx: &mut Tx| {
            tx.instant();
            st.workspace.active_tile_id = tid_sec.clone();
            st.open_tool_flyout = None;
            if !st.draft_points.is_empty() {
                st.draft_points.clear();
                st.draft_tile_id = None;
            } else if st.active_tool != DrawingTool::Cursor {
                st.active_tool = DrawingTool::Cursor;
            } else if !st.hide_all_drawings
                && let Some(hit) = hit_test_tile_at(st, &tid_sec, p.x, p.y)
            {
                st.selected_drawing_id = Some(hit.id);
            } else {
                st.selected_drawing_id = None;
            }
        })
        .child(
            canvas(sh)
                .key(format!("main-canvas-{}", tile.id))
                .w_full()
                .h_full(),
        )
        .children(overlay_labels)
        .children(axis_labels)
        .child(hud_box)
        .child(price_axis_hit);

    if rt.loading && rt.candles.is_empty() {
        pane = pane.child(
            el()
                .key("pane-loading")
                .absolute(plot_w * 0.5 - 70.0, plot_h * 0.5 - 14.0)
                .px(12.0)
                .py(6.0)
                .radius(6.0)
                .fill(t.surface)
                .border(1.0, t.border_strong)
                .shadow(4.0, 14.0, Color::BLACK.alpha(0.32))
                .child(
                    text("Loading live market…")
                        .font(TextStyle::new(11.5, 500.0))
                        .color(t.text_muted),
                ),
        );
    } else if let Some(err) = &rt.error
        && rt.candles.is_empty()
    {
        pane = pane.child(
            el()
                .key("pane-error")
                .absolute(12.0, 86.0)
                .px(10.0)
                .py(6.0)
                .radius(6.0)
                .fill(t.bear.alpha(0.15))
                .border(1.0, t.bear.alpha(0.5))
                .child(
                    text(format!("Feed notice: {err}"))
                        .font(TextStyle::new(11.0, 500.0))
                        .color(t.bear),
                ),
        );
    }

    pane
}

/// Docked Bottom Time X-Axis Strip rendered cleanly BELOW the main pane and all oscillator sub-panes.
/// Features TradingView-style UTC day-boundary bold date labels, crosshair timestamp pill,
/// horizontal drag-to-scale hit zone, and `A` (Auto) / `L` (Log) axis corner controls.
fn build_time_axis_strip(
    s: &AppState,
    tile: &TileState,
    rt_opt: Option<&TileRuntime>,
    tile_w: f32,
    axis_w: f32,
) -> El {
    let t = &s.theme;
    let total_w = tile_w.max(200.0);
    let plot_w = (total_w - axis_w).max(80.0);
    let Some(rt) = rt_opt else {
        return el()
            .key(format!("time-axis-strip-{}", tile.id))
            .w_full()
            .h(TIME_AXIS_H)
            .fill(t.surface);
    };

    let xf = ChartTransform::build(
        &rt.candles,
        rt.bar_spacing,
        rt.right_offset,
        rt.auto_scale,
        rt.manual_price_range,
        tile.log_scale,
        s.workspace.indicators.show_volume_bars,
        &tile.timeframe,
        plot_w,
        (rt.main_size[1]).max(60.0),
    );
    let (vis_i0, vis_i1) = xf.visible_index_range();

    let mut sh = Shape::new();
    sh = sh.line([0.0, 0.0], [total_w, 0.0], 1.0, LineCap::Butt, t.border);
    sh = sh.line([plot_w, 0.0], [plot_w, TIME_AXIS_H], 1.0, LineCap::Butt, t.border);

    let mut labels: Vec<El> = Vec::new();
    let mono_10 = TextStyle::new(10.0, 500.0).mono();
    let mono_10_bold = TextStyle::new(10.0, 700.0).mono();

    if !rt.candles.is_empty() {
        let step_bars = nice_bar_step(xf.bar_spacing, 84.0);
        let mut idx = (vis_i0 / step_bars) * step_bars;
        let mut t_slot = 0usize;
        let mut prev_day: Option<i64> = None;
        while idx <= vis_i1 && idx < rt.candles.len() {
            let x = xf.idx_to_x(idx as f64);
            if x > 26.0 && x < plot_w - 30.0 {
                let ts = rt.candles[idx].time;
                let day_num = ts.div_euclid(86_400);
                let is_day_boundary = prev_day.map(|d| d != day_num).unwrap_or(false);
                prev_day = Some(day_num);
                let (ts_label, is_major) =
                    format_axis_time_smart(ts, &tile.timeframe, is_day_boundary);
                sh = sh.line([x, 0.0], [x, 4.0], 1.0, LineCap::Butt, t.border_strong);
                labels.push(
                    text(ts_label)
                        .key(format!("t-tick-{t_slot}"))
                        .font(if is_major { mono_10_bold } else { mono_10 })
                        .color(if is_major { t.text_muted } else { t.text_dim })
                        .absolute((x - 22.0).max(4.0), 6.0),
                );
                t_slot += 1;
            }
            idx += step_bars;
        }
    }

    // Crosshair timestamp pill aligned to hovered bar
    if let Some([hx, _]) = rt.hover_main
        && hx >= 0.0
        && hx <= plot_w
        && !rt.candles.is_empty()
    {
        let idx = (xf.x_to_idx(hx).round() as isize).clamp(0, rt.candles.len() as isize - 1) as usize;
        let b = &rt.candles[idx];
        labels.push(
            el()
                .key("xhair-time")
                .instant_changes()
                .motion(Spring::NONE)
                .absolute((hx - 46.0).clamp(2.0, (plot_w - 94.0).max(2.0)), 3.0)
                .px(6.0)
                .py(2.0)
                .radius(3.0)
                .fill(t.elevated)
                .border(1.0, t.border_strong)
                .child(
                    text(format_crosshair_time(b.time))
                        .font(TextStyle::new(9.5, 600.0).mono())
                        .color(t.text),
                ),
        );
    }

    let tid_taxis_drag = tile.id.clone();
    let tid_taxis_dbl = tile.id.clone();
    let tid_taxis_wheel = tile.id.clone();
    let tid_auto_btn = tile.id.clone();
    let tid_log_btn = tile.id.clone();
    let p_min_snap = xf.p_min;
    let p_max_snap = xf.p_max;

    let time_axis_hit = el()
        .key(format!("time-axis-hit-{}", tile.id))
        .instant_changes()
        .motion(Spring::NONE)
        .absolute(0.0, 0.0)
        .size(plot_w, TIME_AXIS_H)
        .hit()
        .cursor(Cursor::ResizeEw)
        .on_drag(move |st: &mut AppState, d: &mut Drag, tx: &mut Tx| {
            tx.instant();
            handle_time_axis_drag(st, &tid_taxis_drag, d, plot_w);
        })
        .on_double_press_tx(move |st: &mut AppState, tx: &mut Tx| {
            tx.instant();
            if let Some(r) = st.runtimes.get_mut(&tid_taxis_dbl) {
                fit_tile_viewport(r);
            }
        })
        .on_wheel(move |st: &mut AppState, ev: WheelEvent, tx: &mut Tx| {
            tx.instant();
            handle_chart_wheel(st, &tid_taxis_wheel, ev);
            true
        });

    let auto_active = rt.auto_scale;
    let log_active = tile.log_scale;
    let axis_corner_controls = row()
        .key(format!("axis-corner-{}", tile.id))
        .instant_changes()
        .motion(Spring::NONE)
        .absolute(plot_w + 4.0, 3.0)
        .size((axis_w - 8.0).max(40.0), TIME_AXIS_H - 6.0)
        .gap(4.0)
        .center()
        .child(
            el()
                .key("axis-btn-auto")
                .size(22.0, 18.0)
                .center()
                .radius(4.0)
                .fill(if auto_active { t.accent_soft } else { t.surface_alt })
                .hover_fill(t.elevated)
                .border(0.5, if auto_active { t.accent.alpha(0.6) } else { t.border })
                .cursor(Cursor::Pointer)
                .child(
                    text("A")
                        .font(TextStyle::new(9.5, 700.0).mono())
                        .color(if auto_active { t.accent } else { t.text_dim }),
                )
                .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    if let Some(r) = st.runtimes.get_mut(&tid_auto_btn) {
                        if r.auto_scale {
                            r.auto_scale = false;
                            r.manual_price_range = Some((p_min_snap, p_max_snap));
                        } else {
                            r.auto_scale = true;
                            r.manual_price_range = None;
                        }
                    }
                }),
        )
        .child(
            el()
                .key("axis-btn-log")
                .size(22.0, 18.0)
                .center()
                .radius(4.0)
                .fill(if log_active { t.accent_soft } else { t.surface_alt })
                .hover_fill(t.elevated)
                .border(0.5, if log_active { t.accent.alpha(0.6) } else { t.border })
                .cursor(Cursor::Pointer)
                .child(
                    text("L")
                        .font(TextStyle::new(9.5, 700.0).mono())
                        .color(if log_active { t.accent } else { t.text_dim }),
                )
                .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    if let Some(tl) = st.workspace.tiles.iter_mut().find(|x| x.id == tid_log_btn) {
                        tl.log_scale = !tl.log_scale;
                        st.save_workspace();
                    }
                }),
        );

    el()
        .key(format!("time-axis-strip-{}", tile.id))
        .instant_changes()
        .motion(Spring::NONE)
        .w_full()
        .h(TIME_AXIS_H)
        .fill(t.bg)
        .child(canvas(sh).w_full().h_full())
        .children(labels)
        .child(time_axis_hit)
        .child(axis_corner_controls)
}

/// Renders the exact TradingView `VMC Cipher_B_Divergences` oscillator pane!
/// Back-to-front layer order:
/// 1. Horizontal guides (+100 thick white bar, ±60 solid, ±53 dotted, 0 line, -95..-99 MFI strip)
/// 2. WT1 (sky blue `#90BFF9` filled wave)
/// 3. WT2 (deep royal indigo `#212E84` filled wave)
/// 4. RSI + MFI Money Flow cloud (`#3EE145` green / `#FF3D2E` red) ON TOP of WT1/WT2
/// 5. WT VWAP (`wt1 - wt2`) frosty silver-white translucent wave ON TOP of MFI
/// 6. RSI(14) magenta-purple (`#D946EF`) + Stoch RSI cyan/coral K & D lines
/// 7. Divergence connector lines + WT cross dots + top red dots (+106) + bottom green/gold dots (-106)
fn build_vmc_pane(
    s: &AppState,
    tile: &TileState,
    rt_opt: Option<&TileRuntime>,
    live_size: [f32; 2],
    axis_w: f32,
    pane_grow: f32,
) -> El {
    let t = &s.theme;
    let cfg = &s.workspace.indicators.vmc;
    let Some(rt) = rt_opt else {
        return el().w_full().grow(pane_grow).min_h(80.0).fill(t.bg);
    };

    let total_w = live_size[0].max(200.0);
    let total_h = live_size[1].max(80.0);
    let plot_w = (total_w - axis_w).max(80.0);
    let plot_h = total_h;

    let y_min = -114.0_f64;
    let y_max = 132.0_f64;
    let v_to_y = |v: f64| -> f32 {
        let clamped = v.clamp(y_min, y_max);
        let frac = (clamped - y_min) / (y_max - y_min);
        ((1.0 - frac) * plot_h as f64) as f32
    };
    let y_zero = v_to_y(0.0);

    let ha_owned: Vec<Candle> = if tile.candle_style == CandleStyle::HeikinAshi {
        compute_heikin_ashi(&rt.candles)
    } else {
        Vec::new()
    };
    let display_bars: &[Candle] = if tile.candle_style == CandleStyle::HeikinAshi {
        &ha_owned
    } else {
        &rt.candles
    };

    let xf = ChartTransform::build(
        display_bars,
        rt.bar_spacing,
        rt.right_offset,
        true,
        None,
        tile.log_scale,
        false,
        &tile.timeframe,
        plot_w,
        plot_h,
    );
    let (vis_i0, vis_i1) = xf.visible_index_range();

    let mut sh = Shape::new();
    let mut axis_labels: Vec<El> = Vec::new();
    let mono_9 = TextStyle::new(9.5, 500.0).mono();

    // Right axis border
    sh = sh.line([plot_w, 0.0], [plot_w, plot_h], 1.0, LineCap::Butt, t.border);

    // 1. Horizontal reference levels
    let y_ob3 = v_to_y(cfg.ob_level3); // +100 crisp thick white bar
    let y_ob2 = v_to_y(cfg.ob_level2); // +60 solid
    let y_ob1 = v_to_y(cfg.ob_level1); // +53 dotted
    let y_os1 = v_to_y(cfg.os_level1); // -53 dotted
    let y_os2 = v_to_y(cfg.os_level2); // -60 solid

    let ob3_col = if t.is_light { c("#334155") } else { c("#F8FAFC") };
    sh = sh.line([0.0, y_ob3], [plot_w, y_ob3], 2.2, LineCap::Butt, ob3_col);
    sh = sh.line([0.0, y_ob2], [plot_w, y_ob2], 0.8, LineCap::Butt, c("#64748B").alpha(0.55));
    sh = draw_dashed_line(sh, [0.0, y_ob1], [plot_w, y_ob1], 0.7, 3.0, 3.0, c("#64748B").alpha(0.45));
    sh = sh.line([0.0, y_zero], [plot_w, y_zero], 0.8, LineCap::Butt, c("#94A3B8").alpha(0.50));
    sh = draw_dashed_line(sh, [0.0, y_os1], [plot_w, y_os1], 0.7, 3.0, 3.0, c("#64748B").alpha(0.45));
    sh = sh.line([0.0, y_os2], [plot_w, y_os2], 0.8, LineCap::Butt, c("#64748B").alpha(0.55));

    for (val, lbl) in [(100.0, "100"), (60.0, "60"), (0.0, "0"), (-60.0, "-60"), (-99.0, "-99")] {
        let y = v_to_y(val);
        axis_labels.push(
            text(lbl)
                .key(format!("vmc-tick-{lbl}"))
                .font(mono_9)
                .color(t.text_dim)
                .absolute(plot_w + 6.0, (y - 5.5).clamp(2.0, plot_h - 12.0)),
        );
    }

    let bars = &rt.vmc.bars;
    if !bars.is_empty() {
        let p0 = vis_i0.saturating_sub(2).min(bars.len() - 1);
        let p1 = (vis_i1 + 2).min(bars.len() - 1);
        let px_per_bar = (xf.bar_spacing as f32).max(1.0);

        // 1b. Bottom MFI Polarity Ribbon (-95..-99)
        if cfg.show_mfi_bar {
            let y_top = v_to_y(-94.0);
            let y_bot = v_to_y(-99.5);
            let rh = (y_bot - y_top).max(2.6);
            for i in p0..=p1 {
                if let Some(mfi) = bars[i].rsi_mfi {
                    let x = xf.idx_to_x(i as f64);
                    if x < -px_per_bar || x > plot_w + px_per_bar {
                        continue;
                    }
                    let col_m = if mfi >= 0.0 { c("#22C55E") } else { c("#EF4444") };
                    let x0 = (x - px_per_bar * 0.5).clamp(0.0, plot_w);
                    let x1 = (x + px_per_bar * 0.5 + 0.5).clamp(0.0, plot_w);
                    if x1 > x0 {
                        sh = sh.rect([x0, y_top, x1 - x0, rh], col_m);
                    }
                }
            }
        }

        // Helper to collect `(x, val)` slices
        let collect_series = |extract: fn(&omacharts_core::indicators::vmc::VmcBar) -> Option<f64>| -> Vec<(f32, f64)> {
            let mut out = Vec::with_capacity(p1 - p0 + 1);
            for i in p0..=p1 {
                if let Some(v) = extract(&bars[i]) {
                    let x = xf.idx_to_x(i as f64).clamp(0.0, plot_w);
                    out.push((x, v));
                }
            }
            out
        };

        // 2. WT1 (Light sky blue `#90BFF9` filled wave)
        if cfg.show_wt {
            let wt1_pts = collect_series(|b| b.wt1);
            let wt1_fill = c("#90BFF9").alpha(0.84);
            sh = fill_zero_wave(sh, &wt1_pts, y_zero, &v_to_y, wt1_fill, wt1_fill);
            let stroke_pts: Vec<[f32; 2]> = wt1_pts.iter().map(|&(x, v)| [x, v_to_y(v)]).collect();
            if stroke_pts.len() >= 2 {
                sh = sh.stroke(stroke_pts, 1.1, c("#93C5FD"));
            }

            // 3. WT2 (Deep royal indigo `#212E84` filled wave)
            let wt2_pts = collect_series(|b| b.wt2);
            let wt2_fill = c("#212E84").alpha(0.86);
            sh = fill_zero_wave(sh, &wt2_pts, y_zero, &v_to_y, wt2_fill, wt2_fill);
            let stroke2: Vec<[f32; 2]> = wt2_pts.iter().map(|&(x, v)| [x, v_to_y(v)]).collect();
            if stroke2.len() >= 2 {
                sh = sh.stroke(stroke2, 1.1, c("#3B4FD8"));
            }
        }

        // 4. RSI + MFI Money Flow Cloud ON TOP of WT1 & WT2 (`#3EE145` green / `#FF3D2E` red)
        if cfg.show_mfi {
            let mfi_pts = collect_series(|b| b.rsi_mfi);
            sh = fill_zero_wave(
                sh,
                &mfi_pts,
                y_zero,
                &v_to_y,
                c("#3EE145").alpha(0.62),
                c("#FF3D2E").alpha(0.62),
            );
            let mut prev: Option<(f32, f64)> = None;
            for &(x, v) in &mfi_pts {
                if let Some((px, pv)) = prev {
                    let col_l = if v >= 0.0 { c("#4ADE80") } else { c("#F87171") };
                    sh = sh.line([px, v_to_y(pv)], [x, v_to_y(v)], 1.2, LineCap::Round, col_l);
                }
                prev = Some((x, v));
            }
        }

        // 5. WT VWAP (`wt1 - wt2`) frosty silver-white translucent wave ON TOP of MFI
        if cfg.show_vwap {
            let vwap_pts = collect_series(|b| b.wt_vwap);
            let vwap_col = if t.is_light {
                c("#64748B").alpha(0.42)
            } else {
                c("#F1F5F9").alpha(0.56)
            };
            let vwap_stroke = if t.is_light {
                c("#334155").alpha(0.75)
            } else {
                c("#F8FAFC").alpha(0.85)
            };
            sh = fill_zero_wave(sh, &vwap_pts, y_zero, &v_to_y, vwap_col, vwap_col);
            let stroke_v: Vec<[f32; 2]> = vwap_pts.iter().map(|&(x, v)| [x, v_to_y(v)]).collect();
            if stroke_v.len() >= 2 {
                sh = sh.stroke(stroke_v, 1.0, vwap_stroke);
            }
        }

        // 6. RSI(14) Magenta-Purple (`#D946EF`) + Stoch RSI Cyan/Coral (ON by default!)
        if cfg.show_stoch {
            let k_pts: Vec<[f32; 2]> = collect_series(|b| b.stoch_k)
                .into_iter()
                .map(|(x, v)| [x, v_to_y(v)])
                .collect();
            let d_pts: Vec<[f32; 2]> = collect_series(|b| b.stoch_d)
                .into_iter()
                .map(|(x, v)| [x, v_to_y(v)])
                .collect();
            if k_pts.len() >= 2 {
                sh = sh.stroke(k_pts, 1.05, c("#22D3EE").alpha(0.85));
            }
            if d_pts.len() >= 2 {
                sh = sh.stroke(d_pts, 1.0, c("#FB7185").alpha(0.82));
            }
        }
        if cfg.show_rsi {
            let rsi_pts: Vec<[f32; 2]> = collect_series(|b| b.rsi)
                .into_iter()
                .map(|(x, v)| [x, v_to_y(v)])
                .collect();
            if rsi_pts.len() >= 2 {
                sh = sh.stroke(rsi_pts, 1.45, c("#D946EF"));
            }
        }

        // 7. Divergence Lines
        for div in &rt.vmc.divergences {
            if div.end_index < p0 || div.start_index > p1 {
                continue;
            }
            let x1 = xf.idx_to_x(div.start_index as f64).clamp(0.0, plot_w);
            let x2 = xf.idx_to_x(div.end_index as f64).clamp(0.0, plot_w);
            let y1 = v_to_y(div.start_osc);
            let y2 = v_to_y(div.end_osc);
            let col_d = match (div.source, div.kind) {
                (DivSource::Wt, DivKind::Bull | DivKind::HiddenBull) => c("#22C55E"),
                (DivSource::Wt, DivKind::Bear | DivKind::HiddenBear) => c("#EF4444"),
                (DivSource::Rsi, DivKind::Bull | DivKind::HiddenBull) => c("#C084FC"),
                (DivSource::Rsi, DivKind::Bear | DivKind::HiddenBear) => c("#F43F5E"),
            };
            let w = if div.primary { 1.8 } else { 1.2 };
            sh = sh.line([x1, y1], [x2, y2], w, LineCap::Round, col_d);
        }

        // 8. Signal Dots (WT cross dots, top red +106 dots, bottom green/gold -106 dots)
        for sig in &rt.vmc.signals {
            if sig.index < p0 || sig.index > p1 {
                continue;
            }
            let x = xf.idx_to_x(sig.index as f64);
            if x < 0.0 || x > plot_w {
                continue;
            }
            match sig.kind {
                VmcSignalKind::SmallBull => {
                    sh = draw_dot(sh, x, v_to_y(sig.wt2), 2.5, c("#22C55E"), t.bg);
                }
                VmcSignalKind::SmallBear => {
                    sh = draw_dot(sh, x, v_to_y(sig.wt2), 2.5, c("#EF4444"), t.bg);
                }
                VmcSignalKind::BigBuy => {
                    sh = draw_dot(sh, x, v_to_y(sig.wt2), 4.0, c("#22C55E"), t.bg);
                }
                VmcSignalKind::BigSell => {
                    sh = draw_dot(sh, x, v_to_y(sig.wt2), 4.0, c("#EF4444"), t.bg);
                }
                VmcSignalKind::DivBearDot => {
                    sh = draw_dot(sh, x, v_to_y(106.0), 3.6, c("#EF4444"), t.bg);
                }
                VmcSignalKind::DivBullDot => {
                    sh = draw_dot(sh, x, v_to_y(-106.0), 3.6, c("#22C55E"), t.bg);
                }
                VmcSignalKind::GoldBuy => {
                    sh = draw_dot(sh, x, v_to_y(-106.0), 4.8, c("#FACC15"), t.bg);
                }
            }
        }
    }

    // Live right-axis VMC value pills + top-left HUD (synchronized with hovered bar when hovering)
    let vmc_bar = rt
        .hover_main
        .and_then(|[hx, _]| {
            if hx >= 0.0 && hx <= plot_w && !bars.is_empty() {
                let idx = xf.x_to_idx(hx).round() as isize;
                if idx >= 0 && (idx as usize) < bars.len() {
                    return bars.get(idx as usize);
                }
            }
            None
        })
        .or_else(|| bars.last());

    let wt1_col = if t.is_light { c("#2563EB") } else { c("#90BFF9") };
    let wt2_col = if t.is_light { c("#4338CA") } else { c("#818CF8") };
    let rsi_col = if t.is_light { c("#A21CAF") } else { c("#D946EF") };
    let mut vmc_hud_row = row()
        .gap(7.0)
        .center_y()
        .child(
            text(format!(
                "VMC Cipher B ({} {} {})",
                cfg.wt_channel_len, cfg.wt_average_len, cfg.wt_ma_len
            ))
            .font(TextStyle::new(10.0, 700.0))
            .color(t.text),
        );
    if let Some(cur_b) = vmc_bar {
        let wt1_s = cur_b.wt1.map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into());
        let wt2_s = cur_b.wt2.map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into());
        let mfi_val = cur_b.rsi_mfi.unwrap_or(0.0);
        let mfi_s = cur_b.rsi_mfi.map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into());
        let rsi_s = cur_b.rsi.map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into());
        let mfi_col = if mfi_val >= 0.0 { t.bull } else { t.bear };
        vmc_hud_row = vmc_hud_row
            .child(text(format!("WT1 {wt1_s}")).font(TextStyle::new(10.0, 600.0).mono()).color(wt1_col))
            .child(text(format!("WT2 {wt2_s}")).font(TextStyle::new(10.0, 600.0).mono()).color(wt2_col))
            .child(text(format!("MFI {mfi_s}")).font(TextStyle::new(10.0, 600.0).mono()).color(mfi_col))
            .child(text(format!("RSI {rsi_s}")).font(TextStyle::new(10.0, 600.0).mono()).color(rsi_col));
    }
    if let Some(last) = bars.last() {
        if let Some(w1) = last.wt1 {
            axis_labels.push(
                el()
                    .key("vmc-pill-wt1")
                    .absolute(plot_w + 2.0, (v_to_y(w1) - 7.0).clamp(2.0, plot_h - 15.0))
                    .px(4.0)
                    .py(1.0)
                    .radius(3.0)
                    .fill(t.accent)
                    .child(
                        text(format!("{w1:.1}"))
                            .font(TextStyle::new(9.0, 700.0).mono())
                            .color(t.accent_fg),
                    ),
            );
        }
        if let Some(mfi) = last.rsi_mfi {
            let mcol = if mfi >= 0.0 { c("#16A34A") } else { c("#DC2626") };
            axis_labels.push(
                el()
                    .key("vmc-pill-mfi")
                    .absolute(plot_w + 2.0, (v_to_y(mfi) - 7.0).clamp(2.0, plot_h - 15.0))
                    .px(4.0)
                    .py(1.0)
                    .radius(3.0)
                    .fill(mcol)
                    .child(
                        text(format!("{mfi:.1}"))
                            .font(TextStyle::new(9.0, 700.0).mono())
                            .color(contrast_fg(mcol)),
                    ),
            );
        }
    }

    // Synced vertical crosshair line from main pane
    if let Some([hx, _]) = rt.hover_main
        && hx >= 0.0
        && hx <= plot_w
    {
        sh = draw_dashed_line(sh, [hx, 0.0], [hx, plot_h], 0.75, 3.0, 3.0, t.crosshair.alpha(0.6));
    }

    let tid_layout = tile.id.clone();
    let tid_wheel = tile.id.clone();
    let tid_mag = tile.id.clone();
    let tid_drag = tile.id.clone();
    let tid_dbl = tile.id.clone();
    let tid_move = tile.id.clone();
    let tid_hover = tile.id.clone();

    el()
        .key(format!("vmc-pane-{}", tile.id))
        .instant_changes()
        .motion(Spring::NONE)
        .w_full()
        .grow(pane_grow.clamp(0.14, 0.65))
        .shrink()
        .min_h(80.0)
        .fill(t.bg)
        .clip_soft(0.0)
        .cursor(Cursor::Crosshair)
        .on_layout_tx(move |st: &mut AppState, rect: [f32; 4], tx: &mut Tx| {
            if let Some(r) = st.runtimes.get_mut(&tid_layout)
                && ((r.vmc_size[0] - rect[2]).abs() > 0.5 || (r.vmc_size[1] - rect[3]).abs() > 0.5)
            {
                tx.instant();
                r.vmc_size = [rect[2], rect[3]];
            }
        })
        .on_pointer_move_local(move |st: &mut AppState, p: PointerEvent, tx: &mut Tx| {
            tx.instant();
            if let Some(r) = st.runtimes.get_mut(&tid_move) {
                r.hover_vmc = Some([p.x, p.y]);
                r.hover_main = Some([p.x, -10.0]);
            }
        })
        .on_hover_change(move |st: &mut AppState, inside: bool, tx: &mut Tx| {
            tx.instant();
            if !inside && let Some(r) = st.runtimes.get_mut(&tid_hover) {
                r.hover_vmc = None;
                if r.hover_main.map(|m| m[1] < 0.0).unwrap_or(false) {
                    r.hover_main = None;
                }
            }
        })
        .on_wheel(move |st: &mut AppState, ev: WheelEvent, tx: &mut Tx| {
            tx.instant();
            handle_chart_wheel(st, &tid_wheel, ev);
            true
        })
        .on_magnify(move |st: &mut AppState, ev, tx: &mut Tx| {
            tx.instant();
            handle_chart_zoom(st, &tid_mag, ev.x, (1.0 + ev.delta as f64).clamp(0.75, 1.35));
            true
        })
        .on_drag(move |st: &mut AppState, d: &mut Drag, tx: &mut Tx| {
            tx.instant();
            handle_oscillator_drag(st, &tid_drag, d);
        })
        .on_double_press_tx(move |st: &mut AppState, tx: &mut Tx| {
            tx.instant();
            if let Some(r) = st.runtimes.get_mut(&tid_dbl) {
                fit_tile_viewport(r);
            }
        })
        .child(
            canvas(sh)
                .key(format!("vmc-canvas-{}", tile.id))
                .w_full()
                .h_full(),
        )
        .children(axis_labels)
        .child(
            row()
                .key(format!("vmc-hud-{}", tile.id))
                .instant_changes()
                .motion(Spring::NONE)
                .absolute(8.0, 4.0)
                .px(7.0)
                .py(2.0)
                .gap(6.0)
                .center_y()
                .radius(5.0)
                .fill(t.bg.alpha(0.82))
                .backdrop_blur(6.0)
                .border(0.5, t.border.alpha(0.65))
                .child(vmc_hud_row)
                .child(
                    el()
                        .key(format!("vmc-hud-cfg-{}", tile.id))
                        .size(18.0, 18.0)
                        .center()
                        .radius(3.0)
                        .hover_fill(t.surface_alt)
                        .cursor(Cursor::Pointer)
                        .child(icon_gear(t.text_muted))
                        .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                            tx.instant();
                            st.open_indicators_modal(Some("vmc"));
                        }),
                )
                .child(
                    el()
                        .key(format!("vmc-hud-rm-{}", tile.id))
                        .size(18.0, 18.0)
                        .center()
                        .radius(3.0)
                        .hover_fill(t.bear.alpha(0.18))
                        .cursor(Cursor::Pointer)
                        .child(icon_close_sm(t.text_dim))
                        .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                            tx.instant();
                            st.workspace.indicators.vmc.enabled = false;
                            st.recompute_all_indicators();
                        }),
                ),
        )
}

/// Fills an oscillator series cleanly between `y_zero` and the curve by splitting strictly
/// at zero crossings so every polygon is simple and never self-intersects!
pub(crate) fn fill_zero_wave(
    mut sh: Shape,
    pts: &[(f32, f64)],
    y_zero: f32,
    v_to_y: &impl Fn(f64) -> f32,
    pos_color: Color,
    neg_color: Color,
) -> Shape {
    if pts.len() < 2 {
        return sh;
    }
    let mut run: Vec<[f32; 2]> = Vec::new();
    let mut run_pos: Option<bool> = None;

    let flush = |shape: Shape, run: &mut Vec<[f32; 2]>, is_pos: bool| -> Shape {
        if run.len() >= 2 {
            let x_first = run[0][0];
            let x_last = run[run.len() - 1][0];
            let mut poly = Vec::with_capacity(run.len() + 2);
            poly.push([x_first, y_zero]);
            poly.extend(run.iter().copied());
            poly.push([x_last, y_zero]);
            let col = if is_pos { pos_color } else { neg_color };
            run.clear();
            shape.fill(poly, col)
        } else {
            run.clear();
            shape
        }
    };

    for i in 0..pts.len() {
        let (x, v) = pts[i];
        let is_pos = v >= 0.0;
        let y = v_to_y(v);

        if let Some(prev_pos) = run_pos {
            if prev_pos != is_pos && i > 0 {
                let (px, pv) = pts[i - 1];
                let denom = (v - pv).abs().max(1e-9);
                let frac = (0.0 - pv).abs() / denom;
                let zx = px + (x - px) * frac as f32;
                run.push([zx, y_zero]);
                sh = flush(sh, &mut run, prev_pos);
                run.push([zx, y_zero]);
                run.push([x, y]);
                run_pos = Some(is_pos);
                continue;
            }
        } else {
            run_pos = Some(is_pos);
        }
        run.push([x, y]);
    }

    if let Some(prev_pos) = run_pos {
        sh = flush(sh, &mut run, prev_pos);
    }
    sh
}

pub(crate) fn draw_dot(sh: Shape, cx: f32, cy: f32, r: f32, fill: Color, ring: Color) -> Shape {
    let ro = r + 1.0;
    sh.rounded_rect([cx - ro, cy - ro, ro * 2.0, ro * 2.0], ro, ring)
        .rounded_rect([cx - r, cy - r, r * 2.0, r * 2.0], r, fill)
}

pub(crate) fn draw_dashed_line(
    mut sh: Shape,
    a: [f32; 2],
    b: [f32; 2],
    width: f32,
    dash: f32,
    gap: f32,
    color: Color,
) -> Shape {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len = dx.hypot(dy);
    if len < 0.5 {
        return sh;
    }
    let ux = dx / len;
    let uy = dy / len;
    let period = (dash + gap).max(2.0);
    let mut d = 0.0;
    while d < len {
        let d_end = (d + dash).min(len);
        sh = sh.line(
            [a[0] + ux * d, a[1] + uy * d],
            [a[0] + ux * d_end, a[1] + uy * d_end],
            width,
            LineCap::Butt,
            color,
        );
        d += period;
    }
    sh
}

#[allow(clippy::too_many_arguments)]
fn render_drawing(
    mut sh: Shape,
    d: &Drawing,
    candles: &[Candle],
    xf: &ChartTransform,
    market: &MarketInfo,
    t: &OmaTheme,
    selected: bool,
    overlay_labels: &mut Vec<El>,
    axis_labels: &mut Vec<El>,
) -> Shape {
    let col_d = hex_color(&d.color, t.accent);
    let lw = if selected { d.line_width + 0.8 } else { d.line_width };
    let draw_seg = |s: Shape, a: [f32; 2], b: [f32; 2], w: f32, col: Color| match d.line_style {
        LineStyleKind::Solid => s.line(a, b, w, LineCap::Round, col),
        LineStyleKind::Dashed => draw_dashed_line(s, a, b, w, 7.0, 4.0, col),
        LineStyleKind::Dotted => draw_dashed_line(s, a, b, w, 2.0, 3.0, col),
    };
    let pt_px = |p: ChartPoint| -> [f32; 2] { [xf.time_to_x(candles, p.time), xf.price_to_y(p.price)] };

    match &d.geometry {
        DrawingGeometry::Trendline {
            p1,
            p2,
            extend_left,
            extend_right,
        } => {
            let a = pt_px(*p1);
            let b = pt_px(*p2);
            if let Some((s_a, s_b)) =
                extend_segment(a, b, *extend_left, *extend_right, xf.plot_w, xf.plot_h)
            {
                sh = draw_seg(sh, s_a, s_b, lw, col_d);
            }
        }
        DrawingGeometry::Ray { p1, p2 } => {
            let a = pt_px(*p1);
            let b = pt_px(*p2);
            if let Some((s_a, s_b)) = extend_segment(a, b, false, true, xf.plot_w, xf.plot_h) {
                sh = draw_seg(sh, s_a, s_b, lw, col_d);
            }
        }
        DrawingGeometry::Extended { p1, p2 } => {
            let a = pt_px(*p1);
            let b = pt_px(*p2);
            if let Some((s_a, s_b)) = extend_segment(a, b, true, true, xf.plot_w, xf.plot_h) {
                sh = draw_seg(sh, s_a, s_b, lw, col_d);
            }
        }
        DrawingGeometry::HLine { price } => {
            let y = xf.price_to_y(*price);
            if y >= 0.0 && y <= xf.plot_h {
                sh = draw_seg(sh, [0.0, y], [xf.plot_w, y], lw, col_d);
                axis_labels.push(
                    el()
                        .key(format!("drw-hline-{}", d.id))
                        .absolute(xf.plot_w + 2.0, (y - 8.0).clamp(2.0, xf.plot_h - 16.0))
                        .px(4.0)
                        .py(1.0)
                        .radius(3.0)
                        .fill(col_d)
                        .child(
                            text(format_price(*price, market.price_decimals))
                                .font(TextStyle::new(9.0, 700.0).mono())
                                .color(contrast_fg(col_d)),
                        ),
                );
            }
        }
        DrawingGeometry::HRay { p1 } => {
            let a = pt_px(*p1);
            if a[1] >= 0.0 && a[1] <= xf.plot_h && a[0] <= xf.plot_w {
                sh = draw_seg(sh, [a[0].max(0.0), a[1]], [xf.plot_w, a[1]], lw, col_d);
                axis_labels.push(
                    el()
                        .key(format!("drw-hray-{}", d.id))
                        .absolute(xf.plot_w + 2.0, (a[1] - 8.0).clamp(2.0, xf.plot_h - 16.0))
                        .px(4.0)
                        .py(1.0)
                        .radius(3.0)
                        .fill(col_d)
                        .child(
                            text(format_price(p1.price, market.price_decimals))
                                .font(TextStyle::new(9.0, 700.0).mono())
                                .color(contrast_fg(col_d)),
                        ),
                );
            }
        }
        DrawingGeometry::VLine { time } => {
            let x = xf.time_to_x(candles, *time);
            if x >= 0.0 && x <= xf.plot_w {
                sh = draw_seg(sh, [x, 0.0], [x, xf.plot_h], lw, col_d);
            }
        }
        DrawingGeometry::Channel {
            p1,
            p2,
            p3,
            fill_opacity,
        } => {
            let a = pt_px(*p1);
            let b = pt_px(*p2);
            let c_pt = pt_px(*p3);
            let dy = c_pt[1] - (a[1] + (b[1] - a[1]) * 0.5);
            let a2 = [a[0], a[1] + dy];
            let b2 = [b[0], b[1] + dy];
            sh = sh.fill(vec![a, b, b2, a2], col_d.alpha(*fill_opacity));
            sh = draw_seg(sh, a, b, lw, col_d);
            sh = draw_seg(sh, a2, b2, lw, col_d);
            let ma = [a[0], (a[1] + a2[1]) * 0.5];
            let mb = [b[0], (b[1] + b2[1]) * 0.5];
            sh = draw_dashed_line(sh, ma, mb, 1.0, 5.0, 4.0, col_d.alpha(0.6));
        }
        DrawingGeometry::Fib {
            p1,
            p2,
            levels,
            extend_right,
            fill_opacity,
        } => {
            let a = pt_px(*p1);
            let b = pt_px(*p2);
            let x0 = a[0].min(b[0]).clamp(0.0, xf.plot_w);
            let x1 = if *extend_right {
                xf.plot_w
            } else {
                a[0].max(b[0]).clamp(0.0, xf.plot_w)
            };
            sh = draw_dashed_line(sh, a, b, 1.0, 4.0, 4.0, col_d.alpha(0.65));
            let diff = p2.price - p1.price;

            // Golden Pocket highlight (0.618 to 0.65)
            let gp_hi = xf.price_to_y(p2.price - diff * 0.618);
            let gp_lo = xf.price_to_y(p2.price - diff * 0.65);
            let gy_top = gp_hi.min(gp_lo).clamp(0.0, xf.plot_h);
            let gy_bot = gp_hi.max(gp_lo).clamp(0.0, xf.plot_h);
            if gy_bot > gy_top && x1 > x0 {
                sh = sh.rect(
                    [x0, gy_top, x1 - x0, gy_bot - gy_top],
                    c("#FACC15").alpha((*fill_opacity * 2.2).clamp(0.12, 0.25)),
                );
            }

            for (lvl_idx, lvl) in levels.iter().filter(|l| l.enabled).enumerate() {
                let price = p2.price - diff * lvl.ratio;
                let y = xf.price_to_y(price);
                if y < 0.0 || y > xf.plot_h {
                    continue;
                }
                let lcol = hex_color(&lvl.color, col_d);
                sh = sh.line([x0, y], [x1, y], 1.1, LineCap::Butt, lcol.alpha(0.85));
                if x1 - x0 > 40.0 {
                    let y_off = if (lvl.ratio - 0.65).abs() < 0.005 { 1.5 } else { -11.5 };
                    overlay_labels.push(
                        text(format!(
                            "{:.3} ({})",
                            lvl.ratio,
                            format_price(price, market.price_decimals)
                        ))
                        .key(format!("drw-fib-{}-{lvl_idx}", d.id))
                        .font(TextStyle::new(9.0, 600.0).mono())
                        .color(lcol)
                        .absolute((x0 + 4.0).clamp(2.0, xf.plot_w - 110.0), (y + y_off).clamp(2.0, xf.plot_h - 14.0)),
                    );
                }
            }
        }
        DrawingGeometry::Rect {
            p1,
            p2,
            fill_opacity,
            show_midline,
        } => {
            let a = pt_px(*p1);
            let b = pt_px(*p2);
            let x0 = a[0].min(b[0]);
            let y0 = a[1].min(b[1]);
            let w = (a[0] - b[0]).abs().max(2.0);
            let h = (a[1] - b[1]).abs().max(2.0);
            sh = sh.rect([x0, y0, w, h], col_d.alpha(*fill_opacity));
            sh = sh.stroke_with(
                vec![[x0, y0], [x0 + w, y0], [x0 + w, y0 + h], [x0, y0 + h]],
                true,
                lw,
                LineCap::Butt,
                col_d,
            );
            if *show_midline {
                sh = draw_dashed_line(
                    sh,
                    [x0, y0 + h * 0.5],
                    [x0 + w, y0 + h * 0.5],
                    1.0,
                    4.0,
                    4.0,
                    col_d.alpha(0.65),
                );
            }
        }
        DrawingGeometry::LongPos {
            entry,
            stop_price,
            target_price,
            end_time,
            leverage,
        }
        | DrawingGeometry::ShortPos {
            entry,
            stop_price,
            target_price,
            end_time,
            leverage,
        } => {
            let is_long = matches!(d.geometry, DrawingGeometry::LongPos { .. });
            let x0 = xf.time_to_x(candles, entry.time);
            let x1 = xf.time_to_x(candles, *end_time).max(x0 + 42.0);
            let y_ent = xf.price_to_y(entry.price);
            let y_tgt = xf.price_to_y(*target_price);
            let y_stp = xf.price_to_y(*stop_price);

            let ty0 = y_ent.min(y_tgt);
            let th = (y_ent - y_tgt).abs().max(2.0);
            let sy0 = y_ent.min(y_stp);
            let sh_h = (y_ent - y_stp).abs().max(2.0);

            sh = sh.rect([x0, ty0, x1 - x0, th], t.bull.alpha(0.22));
            sh = sh.rect([x0, sy0, x1 - x0, sh_h], t.bear.alpha(0.22));
            sh = sh.line([x0, y_ent], [x1, y_ent], 1.4, LineCap::Butt, t.text);
            sh = sh.line([x0, y_tgt], [x1, y_tgt], 1.2, LineCap::Butt, t.bull);
            sh = sh.line([x0, y_stp], [x1, y_stp], 1.2, LineCap::Butt, t.bear);

            let risk = (entry.price - stop_price).abs().max(1e-9);
            let reward = (target_price - entry.price).abs();
            let rr = reward / risk;
            let tp_pct = (reward / entry.price.max(1e-9)) * 100.0 * leverage;
            let side = if is_long { "LONG" } else { "SHORT" };
            overlay_labels.push(
                el()
                    .key(format!("drw-pos-{}", d.id))
                    .absolute(x0 + 6.0, (y_ent - 11.0).clamp(4.0, xf.plot_h - 20.0))
                    .px(6.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(t.surface.alpha(0.94))
                    .border(1.0, t.border_strong)
                    .child(
                        text(format!("{side} R:R {rr:.2} · +{tp_pct:.1}% ({leverage:.0}x)"))
                            .font(TextStyle::new(9.5, 700.0).mono())
                            .color(t.text),
                    ),
            );
        }
        DrawingGeometry::Frvp {
            start_time,
            end_time,
            row_count,
            value_area_pct,
        } => {
            let t0 = (*start_time).min(*end_time);
            let t1 = (*start_time).max(*end_time);
            let x0 = xf.time_to_x(candles, t0).clamp(0.0, xf.plot_w);
            let x1 = xf.time_to_x(candles, t1).clamp(0.0, xf.plot_w);
            let i0 = candles.partition_point(|c| c.time < t0);
            let i1 = candles.partition_point(|c| c.time <= t1).saturating_sub(1);
            if i0 <= i1 && i1 < candles.len() && x1 > x0 + 6.0 {
                if let Some(vp) = compute_volume_profile(
                    candles,
                    i0,
                    i1,
                    *row_count,
                    *value_area_pct,
                    omacharts_core::indicators::VrvpVolumeSource::Auto,
                    market.tick(),
                ) {
                    let max_w = (x1 - x0) * 0.72;
                    for bin in &vp.bins {
                        if bin.total_volume <= 0.0 || vp.max_bin_volume <= 0.0 {
                            continue;
                        }
                        let yt = xf.price_to_y(bin.price_high).clamp(0.0, xf.plot_h);
                        let yb = xf.price_to_y(bin.price_low).clamp(0.0, xf.plot_h);
                        let span_px = (yb - yt).abs();
                        let gap = if span_px > 4.5 { 0.85 } else if span_px > 2.2 { 0.35 } else { 0.0 };
                        let rh = (span_px - gap).max(1.0);
                        let bw = ((bin.total_volume / vp.max_bin_volume) as f32) * max_w;
                        let a = if bin.in_value_area { 0.65 } else { 0.25 };
                        sh = sh.rect([x0, yt, bw, rh], t.vrvp_up.alpha(a));
                    }
                    let ypoc = xf.price_to_y(vp.poc_price).clamp(0.0, xf.plot_h);
                    sh = sh.line([x0, ypoc], [x1, ypoc], 1.6, LineCap::Butt, t.poc);
                }
            }
            sh = sh.line([x0, 0.0], [x0, xf.plot_h], 1.2, LineCap::Butt, col_d.alpha(0.75));
            sh = sh.line([x1, 0.0], [x1, xf.plot_h], 1.2, LineCap::Butt, col_d.alpha(0.75));
        }
        DrawingGeometry::Measure { p1, p2 } => {
            let a = pt_px(*p1);
            let b = pt_px(*p2);
            let up = p2.price >= p1.price;
            let mcol = if up { t.bull } else { t.bear };
            let x0 = a[0].min(b[0]);
            let y0 = a[1].min(b[1]);
            let w = (a[0] - b[0]).abs().max(2.0);
            let h = (a[1] - b[1]).abs().max(2.0);
            sh = sh.rect([x0, y0, w, h], mcol.alpha(0.18));
            sh = sh.line(a, b, 1.3, LineCap::Round, mcol);

            let dp = p2.price - p1.price;
            let pct = (dp / p1.price.max(1e-9)) * 100.0;
            let bars = ((p2.time - p1.time).abs() / xf.bar_step_sec.max(1)) as i64;
            overlay_labels.push(
                el()
                    .key(format!("drw-meas-{}", d.id))
                    .absolute((x0 + w * 0.5 - 58.0).clamp(4.0, xf.plot_w - 130.0), (y0 - 20.0).max(4.0))
                    .px(6.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(mcol)
                    .child(
                        text(format!(
                            "{:+.2}% ({}) · {} bars",
                            pct,
                            format_price(dp, market.price_decimals),
                            bars
                        ))
                        .font(TextStyle::new(9.5, 700.0).mono())
                        .color(contrast_fg(mcol)),
                    ),
            );
        }
        DrawingGeometry::Brush { points } => {
            let px: Vec<[f32; 2]> = points.iter().map(|&p| pt_px(p)).collect();
            if px.len() >= 2 {
                sh = sh.stroke(px, lw, col_d);
            }
        }
        DrawingGeometry::Text {
            point,
            text: body,
            font_size,
        } => {
            let a = pt_px(*point);
            overlay_labels.push(
                el()
                    .key(format!("drw-txt-{}", d.id))
                    .absolute(a[0].clamp(2.0, xf.plot_w - 80.0), a[1].clamp(2.0, xf.plot_h - 20.0))
                    .px(6.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(t.surface.alpha(0.94))
                    .border(if selected { 1.5 } else { 1.0 }, col_d)
                    .child(
                        text(body.clone())
                            .font(TextStyle::new(*font_size, 600.0))
                            .color(t.text),
                    ),
            );
        }
    }

    // TradingView-style crisp interactive control handles on the selected drawing!
    if selected {
        let ring_col = if d.locked { t.text_dim } else { col_d };
        for (_, pt) in drawing_handles(d, candles, xf) {
            if pt[0] >= -8.0 && pt[0] <= xf.plot_w + 8.0 && pt[1] >= -8.0 && pt[1] <= xf.plot_h + 8.0 {
                // Halo shadow + crisp outer colored ring (6.2px) + bright white interior (4.2px)
                sh = sh
                    .rounded_rect([pt[0] - 7.5, pt[1] - 7.5, 15.0, 15.0], 7.5, t.bg.alpha(0.55))
                    .rounded_rect([pt[0] - 6.0, pt[1] - 6.0, 12.0, 12.0], 6.0, ring_col)
                    .rounded_rect([pt[0] - 4.0, pt[1] - 4.0, 8.0, 8.0], 4.0, Color::WHITE);
            }
        }
    }

    sh
}

/// True infinite parametric Liang-Barsky extension + clipping to `[0..w, 0..h]`.
/// Rays, Extended Lines, and Extended Trendlines ALWAYS span cleanly edge-to-edge at ANY zoom/pan!
fn extend_segment(
    a: [f32; 2],
    b: [f32; 2],
    ext_l: bool,
    ext_r: bool,
    w: f32,
    h: f32,
) -> Option<([f32; 2], [f32; 2])> {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    if dx.abs() < 1e-4 && dy.abs() < 1e-4 {
        return None;
    }
    let t_min = if ext_l { f32::NEG_INFINITY } else { 0.0 };
    let t_max = if ext_r { f32::INFINITY } else { 1.0 };
    clip_segment_to_rect(a, b, t_min, t_max, 0.0, 0.0, w, h)
}

/// Exact parametric Liang-Barsky clipping with optional infinite bounds (`NEG_INFINITY` / `INFINITY`).
fn clip_segment_to_rect(
    a: [f32; 2],
    b: [f32; 2],
    mut t0: f32,
    mut t1: f32,
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
) -> Option<([f32; 2], [f32; 2])> {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let checks = [
        (-dx, a[0] - min_x),
        (dx, max_x - a[0]),
        (-dy, a[1] - min_y),
        (dy, max_y - a[1]),
    ];
    for (p, q) in checks {
        if p.abs() < 1e-6 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    if !t0.is_finite() || !t1.is_finite() || t1 < t0 {
        return None;
    }
    Some((
        [a[0] + t0 * dx, a[1] + t0 * dy],
        [a[0] + t1 * dx, a[1] + t1 * dy],
    ))
}

fn build_draft_drawing(
    market_key: &str,
    tool: DrawingTool,
    pts: &[ChartPoint],
    curr: ChartPoint,
    accent_hex: &str,
    bar_step_sec: i64,
) -> Option<Drawing> {
    let p1 = *pts.first()?;
    let now = chrono::Utc::now().timestamp();
    let id = format!(
        "drw-{}-{}-{}",
        now,
        p1.time,
        (curr.price.to_bits() ^ (tool as u64).wrapping_mul(131)) & 0xFFFF
    );
    let (color, geometry): (&str, DrawingGeometry) = match tool {
        DrawingTool::Trendline => (
            accent_hex,
            DrawingGeometry::Trendline {
                p1,
                p2: curr,
                extend_left: false,
                extend_right: false,
            },
        ),
        DrawingTool::Ray => (accent_hex, DrawingGeometry::Ray { p1, p2: curr }),
        DrawingTool::Extended => (accent_hex, DrawingGeometry::Extended { p1, p2: curr }),
        DrawingTool::HLine => ("#F59E0B", DrawingGeometry::HLine { price: p1.price }),
        DrawingTool::HRay => ("#F59E0B", DrawingGeometry::HRay { p1 }),
        DrawingTool::VLine => ("#A1A1AA", DrawingGeometry::VLine { time: p1.time }),
        DrawingTool::Channel => {
            let p2 = pts.get(1).copied().unwrap_or(curr);
            let p3 = if pts.len() >= 2 {
                curr
            } else {
                ChartPoint {
                    time: p2.time,
                    price: p2.price * 1.01,
                }
            };
            (
                accent_hex,
                DrawingGeometry::Channel {
                    p1,
                    p2,
                    p3,
                    fill_opacity: 0.14,
                },
            )
        }
        DrawingTool::Fib => (
            "#FACC15",
            DrawingGeometry::Fib {
                p1,
                p2: curr,
                levels: default_fib_levels(),
                extend_right: true,
                fill_opacity: 0.08,
            },
        ),
        DrawingTool::Rect => (
            accent_hex,
            DrawingGeometry::Rect {
                p1,
                p2: curr,
                fill_opacity: 0.16,
                show_midline: true,
            },
        ),
        DrawingTool::LongPos => {
            let (stop, target) = if curr.price > p1.price {
                let reward = (curr.price - p1.price).max(p1.price * 0.01);
                ((p1.price - reward * 0.5).max(0.0), p1.price + reward)
            } else {
                let risk = (p1.price - curr.price).max(p1.price * 0.01);
                ((p1.price - risk).max(0.0), p1.price + risk * 2.0)
            };
            (
                "#26A69A",
                DrawingGeometry::LongPos {
                    entry: p1,
                    stop_price: stop,
                    target_price: target,
                    end_time: curr.time.max(p1.time + bar_step_sec.max(60) * 12),
                    leverage: 5.0,
                },
            )
        }
        DrawingTool::ShortPos => {
            let (stop, target) = if curr.price < p1.price {
                let reward = (p1.price - curr.price).max(p1.price * 0.01);
                (p1.price + reward * 0.5, (p1.price - reward).max(0.0))
            } else {
                let risk = (curr.price - p1.price).max(p1.price * 0.01);
                (p1.price + risk, (p1.price - risk * 2.0).max(0.0))
            };
            (
                "#EF5350",
                DrawingGeometry::ShortPos {
                    entry: p1,
                    stop_price: stop,
                    target_price: target,
                    end_time: curr.time.max(p1.time + bar_step_sec.max(60) * 12),
                    leverage: 5.0,
                },
            )
        }
        DrawingTool::Frvp => (
            accent_hex,
            DrawingGeometry::Frvp {
                start_time: p1.time,
                end_time: curr.time,
                row_count: 120,
                value_area_pct: 70.0,
            },
        ),
        DrawingTool::Measure => (accent_hex, DrawingGeometry::Measure { p1, p2: curr }),
        DrawingTool::Brush => {
            let mut all = pts.to_vec();
            all.push(curr);
            (accent_hex, DrawingGeometry::Brush { points: all })
        }
        DrawingTool::Text | DrawingTool::Cursor => return None,
    };

    Some(Drawing {
        id,
        market_key: market_key.to_string(),
        color: color.into(),
        line_width: 1.6,
        line_style: LineStyleKind::Solid,
        locked: false,
        visible: true,
        label: None,
        geometry,
        updated_at: now,
        deleted: false,
    })
}

fn tile_axis_w(st: &AppState, tile_id: &str) -> f32 {
    let Some(tile) = st.workspace.tiles.iter().find(|t| t.id == tile_id) else {
        return 86.0;
    };
    let market = st.market_for_key(&tile.market_key);
    st.runtimes
        .get(tile_id)
        .map(|r| compute_axis_w(&r.candles, market.price_decimals))
        .unwrap_or(86.0)
}

fn scale_price_range(orig_min: f64, orig_max: f64, ratio: f64, log_scale: bool) -> (f64, f64) {
    let ratio = ratio.clamp(0.1, 14.0);
    if log_scale {
        let lmin = orig_min.max(1e-8).ln();
        let lmax = orig_max.max(orig_min * 1.001).ln();
        let mid = (lmin + lmax) * 0.5;
        let half = ((lmax - lmin) * 0.5 * ratio).max(1e-5);
        ((mid - half).exp().max(1e-8), (mid + half).exp())
    } else {
        let mid = (orig_min + orig_max) * 0.5;
        let half = ((orig_max - orig_min) * 0.5 * ratio).max(1e-9);
        (mid - half, mid + half)
    }
}

fn current_tile_price_range(st: &AppState, tile_id: &str, plot_h: f32) -> Option<(f64, f64, bool)> {
    let tile = st.workspace.tiles.iter().find(|t| t.id == tile_id)?;
    let rt = st.runtimes.get(tile_id)?;
    let axis_w = tile_axis_w(st, tile_id);
    let plot_w = (rt.main_size[0] - axis_w).max(80.0);
    let ha_owned: Vec<Candle> = if tile.candle_style == CandleStyle::HeikinAshi {
        compute_heikin_ashi(&rt.candles)
    } else {
        Vec::new()
    };
    let display_bars: &[Candle] = if tile.candle_style == CandleStyle::HeikinAshi {
        &ha_owned
    } else {
        &rt.candles
    };
    let xf = ChartTransform::build(
        display_bars,
        rt.bar_spacing,
        rt.right_offset,
        rt.auto_scale,
        rt.manual_price_range,
        tile.log_scale,
        st.workspace.indicators.show_volume_bars,
        &tile.timeframe,
        plot_w,
        plot_h.max(60.0),
    );
    Some((xf.p_min, xf.p_max, tile.log_scale))
}

fn handle_price_axis_drag(st: &mut AppState, tile_id: &str, d: &mut Drag, plot_h: f32) {
    match d.phase {
        Phase::Down => {
            if let Some((orig_min, orig_max, log_scale)) = current_tile_price_range(st, tile_id, plot_h) {
                st.drag_mode = Some(ChartDragMode::ScalePriceAxis {
                    tile_id: tile_id.to_string(),
                    start_y: d.y,
                    plot_h: plot_h.max(60.0),
                    orig_min,
                    orig_max,
                    log_scale,
                });
            }
        }
        Phase::Move => {
            if let Some(ChartDragMode::ScalePriceAxis {
                tile_id: tid,
                start_y,
                plot_h: ph,
                orig_min,
                orig_max,
                log_scale,
            }) = st.drag_mode.clone()
                && let Some(r) = st.runtimes.get_mut(&tid)
            {
                // Exact TradingView `price-scale.ts::scaleTo` sensitivity curve
                let offset = (ph - 1.0).max(20.0) * 0.2;
                let ratio = ((d.y + offset).max(4.0) / (start_y + offset).max(4.0)) as f64;
                r.auto_scale = false;
                r.manual_price_range = Some(scale_price_range(orig_min, orig_max, ratio, log_scale));
            }
        }
        Phase::Up => {
            if let Some(ChartDragMode::ScalePriceAxis {
                tile_id: tid,
                orig_min,
                orig_max,
                ..
            }) = st.drag_mode.take()
                && d.cancelled()
                && let Some(r) = st.runtimes.get_mut(&tid)
            {
                r.manual_price_range = Some((orig_min, orig_max));
            }
        }
    }
}

fn handle_price_axis_wheel(st: &mut AppState, tile_id: &str, ratio: f64, plot_h: f32) {
    if let Some((orig_min, orig_max, log_scale)) = current_tile_price_range(st, tile_id, plot_h)
        && let Some(r) = st.runtimes.get_mut(tile_id)
    {
        r.auto_scale = false;
        r.manual_price_range = Some(scale_price_range(orig_min, orig_max, ratio, log_scale));
    }
}

fn handle_time_axis_drag(st: &mut AppState, tile_id: &str, d: &mut Drag, plot_w: f32) {
    match d.phase {
        Phase::Down => {
            if let Some(r) = st.runtimes.get(tile_id) {
                st.drag_mode = Some(ChartDragMode::ScaleTimeAxis {
                    tile_id: tile_id.to_string(),
                    start_x: d.x,
                    plot_w: plot_w.max(80.0),
                    start_bar_spacing: r.bar_spacing,
                });
            }
        }
        Phase::Move => {
            if let Some(ChartDragMode::ScaleTimeAxis {
                tile_id: tid,
                start_x,
                plot_w: pw,
                start_bar_spacing,
            }) = st.drag_mode.clone()
                && let Some(r) = st.runtimes.get_mut(&tid)
            {
                // Exact TradingView `time-scale.ts::scaleTo`: grabbed timestamp tracks cursor while right edge stays pinned
                let old_dist = (pw - start_x).max(20.0) as f64;
                let new_dist = (pw - d.x).max(20.0) as f64;
                let max_bs = (pw as f64 * 0.5).max(50.0);
                r.bar_spacing = (start_bar_spacing * (new_dist / old_dist)).clamp(MIN_BAR_SPACING, max_bs);
            }
            st.maybe_backfill_history(tile_id);
        }
        Phase::Up => {
            if let Some(ChartDragMode::ScaleTimeAxis {
                tile_id: tid,
                start_bar_spacing,
                ..
            }) = st.drag_mode.take()
                && d.cancelled()
                && let Some(r) = st.runtimes.get_mut(&tid)
            {
                r.bar_spacing = start_bar_spacing;
            }
        }
    }
}

pub(crate) fn handle_chart_wheel(st: &mut AppState, tile_id: &str, ev: WheelEvent) {
    let axis_w = tile_axis_w(st, tile_id);
    if ev.dx.abs() > ev.dy.abs() * 1.2 && ev.dx.abs() > 0.5 {
        // Horizontal trackpad pan
        if let Some(rt) = st.runtimes.get_mut(tile_id) {
            let plot_w = (rt.main_size[0] - axis_w).max(80.0) as f64;
            let vis_count = (plot_w / rt.bar_spacing.max(MIN_BAR_SPACING)).max(MIN_VISIBLE_BARS);
            let delta_bars = ev.dx as f64 / rt.bar_spacing.max(MIN_BAR_SPACING);
            rt.right_offset = clamp_right_offset(rt.right_offset - delta_bars, rt.candles.len(), vis_count);
        }
        st.maybe_backfill_history(tile_id);
        return;
    }
    // Wheel UP (dy < 0) zooms IN (larger bar_spacing), Wheel DOWN (dy > 0) zooms OUT (smaller bar_spacing)
    let scale = if ev.dy < 0.0 { 1.12 } else { 1.0 / 1.12 };
    handle_chart_zoom(st, tile_id, ev.x, scale);
}

/// Exact TradingView `time-scale.ts::zoom`: pins the candle under `cursor_x` to the sub-pixel!
pub(crate) fn handle_chart_zoom(st: &mut AppState, tile_id: &str, cursor_x: f32, scale: f64) {
    let axis_w = tile_axis_w(st, tile_id);
    if let Some(rt) = st.runtimes.get_mut(tile_id) {
        let plot_w = (rt.main_size[0] - axis_w).max(80.0) as f64;
        let max_bs = (plot_w * 0.5).max(50.0);
        let old_bs = rt.bar_spacing.clamp(MIN_BAR_SPACING, max_bs);
        let new_bs = (old_bs * scale).clamp(MIN_BAR_SPACING, max_bs);
        if (new_bs - old_bs).abs() < 1e-6 {
            return;
        }
        let cx = (cursor_x as f64).clamp(0.0, plot_w);
        let bars_from_right_old = ((plot_w - cx) / old_bs) - 0.5;
        let bars_from_right_new = ((plot_w - cx) / new_bs) - 0.5;
        let new_ro = rt.right_offset - bars_from_right_old + bars_from_right_new;
        let vis_count = (plot_w / new_bs).max(MIN_VISIBLE_BARS);
        rt.bar_spacing = new_bs;
        rt.right_offset = clamp_right_offset(new_ro, rt.candles.len(), vis_count);
    }
    st.maybe_backfill_history(tile_id);
}

/// Horizontal pan handler for oscillator sub-panes (VMC Cipher B, RSI, MACD, StochRSI, Squeeze,
/// ATR, ADX, CVD). Shares the tile's time-axis viewport without touching drawings or price bounds.
pub(crate) fn handle_oscillator_drag(st: &mut AppState, tile_id: &str, d: &mut Drag) {
    st.workspace.active_tile_id = tile_id.to_string();
    let axis_w = tile_axis_w(st, tile_id);
    match d.phase {
        Phase::Down => {
            st.open_tool_flyout = None;
            st.drawing_popover = DrawingPopover::None;
            if let Some(r) = st.runtimes.get(tile_id) {
                st.drag_mode = Some(ChartDragMode::Pan {
                    tile_id: tile_id.to_string(),
                    start_right_offset: r.right_offset,
                    bar_spacing: r.bar_spacing.max(MIN_BAR_SPACING),
                    start_price_range: None,
                    internal_h: 1.0,
                    log_scale: false,
                });
            }
        }
        Phase::Move => {
            if let Some(ChartDragMode::Pan {
                tile_id: tid,
                start_right_offset,
                bar_spacing,
                ..
            }) = st.drag_mode.clone()
                && tid == tile_id
            {
                if let Some(r) = st.runtimes.get_mut(&tid) {
                    r.hover_main = Some([d.x, -10.0]);
                    let plot_w = (r.main_size[0] - axis_w).max(80.0) as f64;
                    let vis_count =
                        (plot_w / bar_spacing.max(MIN_BAR_SPACING)).max(MIN_VISIBLE_BARS);
                    r.right_offset = clamp_right_offset(
                        start_right_offset - (d.dx as f64 / bar_spacing.max(MIN_BAR_SPACING)),
                        r.candles.len(),
                        vis_count,
                    );
                }
                st.maybe_backfill_history(&tid);
            }
        }
        Phase::Up => {
            if let Some(ChartDragMode::Pan { tile_id: tid, .. }) = st.drag_mode.take() {
                st.maybe_backfill_history(&tid);
            }
        }
    }
}

fn handle_chart_drag(st: &mut AppState, tile_id: &str, d: &mut Drag, tx: &mut Tx) {
    let Some(tile) = st.workspace.tiles.iter().find(|t| t.id == tile_id).cloned() else {
        return;
    };
    st.workspace.active_tile_id = tile_id.to_string();

    let Some(rt) = st.runtimes.get(tile_id).cloned() else {
        return;
    };
    let axis_w = tile_axis_w(st, tile_id);
    let plot_w = (rt.main_size[0] - axis_w).max(80.0);
    let plot_h = rt.main_size[1].max(60.0);
    let ha_owned: Vec<Candle> = if tile.candle_style == CandleStyle::HeikinAshi {
        compute_heikin_ashi(&rt.candles)
    } else {
        Vec::new()
    };
    let display_bars: &[Candle] = if tile.candle_style == CandleStyle::HeikinAshi {
        &ha_owned
    } else {
        &rt.candles
    };

    let mut xf = ChartTransform::build(
        display_bars,
        rt.bar_spacing,
        rt.right_offset,
        rt.auto_scale,
        rt.manual_price_range,
        tile.log_scale,
        st.workspace.indicators.show_volume_bars,
        &tile.timeframe,
        plot_w,
        plot_h,
    );
    let accent_hex = st.theme.accent_hex.clone();

    match d.phase {
        Phase::Down => {
            st.open_tool_flyout = None;
            st.drawing_popover = DrawingPopover::None;
            if st.active_tool == DrawingTool::Cursor {
                if !st.hide_all_drawings
                    && let Some((hit, handle)) = hit_test_drawing_handle(
                        &rt.drawings,
                        st.selected_drawing_id.as_deref(),
                        display_bars,
                        &xf,
                        d.x,
                        d.y,
                    )
                {
                    st.selected_drawing_id = Some(hit.id.clone());
                    if !hit.locked && !st.lock_all_drawings {
                        st.drag_mode = Some(ChartDragMode::EditDrawingHandle {
                            tile_id: tile_id.to_string(),
                            drawing_id: hit.id.clone(),
                            handle,
                            orig: hit,
                        });
                    }
                } else if !st.hide_all_drawings
                    && let Some(hit) = hit_test_drawing(&rt.drawings, display_bars, &xf, d.x, d.y)
                {
                    st.selected_drawing_id = Some(hit.id.clone());
                    if !hit.locked && !st.lock_all_drawings {
                        let sp = xf.snap_point(display_bars, d.x, d.y, MagnetMode::Off);
                        st.drag_mode = Some(ChartDragMode::MoveDrawing {
                            tile_id: tile_id.to_string(),
                            drawing_id: hit.id.clone(),
                            orig: hit,
                            start_time: sp.time,
                            start_price: sp.price,
                        });
                    }
                } else {
                    st.selected_drawing_id = None;
                    st.drag_mode = Some(ChartDragMode::Pan {
                        tile_id: tile_id.to_string(),
                        start_right_offset: rt.right_offset,
                        bar_spacing: xf.bar_spacing,
                        start_price_range: if !rt.auto_scale {
                            Some((xf.p_min, xf.p_max))
                        } else {
                            None
                        },
                        internal_h: xf.internal_h,
                        log_scale: tile.log_scale,
                    });
                }
            } else {
                let pt = xf.snap_point(display_bars, d.x, d.y, st.magnet);
                match st.active_tool {
                    DrawingTool::HLine | DrawingTool::HRay | DrawingTool::VLine => {
                        if let Some(drw) = build_draft_drawing(
                            &tile.market_key,
                            st.active_tool,
                            &[pt],
                            pt,
                            &accent_hex,
                            xf.bar_step_sec,
                        ) {
                            st.push_drawing(tile_id, drw);
                            st.finish_drawing_placement();
                        }
                    }
                    DrawingTool::Text => {
                        st.text_note_input = TextEdit::new("Note");
                        st.modal = crate::state::ActiveModal::TextNote {
                            tile_id: tile_id.to_string(),
                            point: pt,
                        };
                        tx.focus("input-text-note", false);
                    }
                    DrawingTool::Brush => {
                        if let Some(drw) = build_draft_drawing(
                            &tile.market_key,
                            DrawingTool::Brush,
                            &[pt],
                            pt,
                            &accent_hex,
                            xf.bar_step_sec,
                        ) {
                            let id = drw.id.clone();
                            st.push_drawing(tile_id, drw);
                            st.drag_mode = Some(ChartDragMode::Brush {
                                tile_id: tile_id.to_string(),
                                drawing_id: id,
                            });
                        }
                    }
                    _ => {
                        let needed = match st.active_tool {
                            DrawingTool::Channel => 3,
                            _ => 2,
                        };
                        if st.draft_tile_id.as_deref() != Some(tile_id) {
                            st.draft_points.clear();
                            st.draft_tile_id = Some(tile_id.to_string());
                        }
                        st.draft_points.push(pt);
                        if st.draft_points.len() >= needed {
                            let pts = std::mem::take(&mut st.draft_points);
                            st.draft_tile_id = None;
                            let last_pt = *pts.last().unwrap();
                            if let Some(drw) = build_draft_drawing(
                                &tile.market_key,
                                st.active_tool,
                                &pts[..pts.len() - 1],
                                last_pt,
                                &accent_hex,
                                xf.bar_step_sec,
                            ) {
                                st.push_drawing(tile_id, drw);
                                st.finish_drawing_placement();
                            }
                        }
                    }
                }
            }
        }
        Phase::Move => {
            if let Some(r) = st.runtimes.get_mut(tile_id) {
                r.hover_main = Some([d.x, d.y]);
            }
            // Gentle TradingView edge auto-pan when dragging a line/handle to viewport edge!
            let is_drawing_drag = matches!(
                st.drag_mode,
                Some(ChartDragMode::EditDrawingHandle { .. } | ChartDragMode::MoveDrawing { .. })
            ) || (st.drag_mode.is_none()
                && st.draft_tile_id.as_deref() == Some(tile_id)
                && !st.draft_points.is_empty());
            if is_drawing_drag && (d.x < 18.0 || d.x > plot_w - 18.0) {
                let pan_step = if d.x > plot_w - 18.0 { 0.6 } else { -0.6 };
                if let Some(r) = st.runtimes.get_mut(tile_id) {
                    let vis_count =
                        (plot_w as f64 / r.bar_spacing.max(MIN_BAR_SPACING)).max(MIN_VISIBLE_BARS);
                    r.right_offset = clamp_right_offset(
                        r.right_offset + pan_step,
                        r.candles.len(),
                        vis_count,
                    );
                    xf = ChartTransform::build(
                        display_bars,
                        r.bar_spacing,
                        r.right_offset,
                        r.auto_scale,
                        r.manual_price_range,
                        tile.log_scale,
                        st.workspace.indicators.show_volume_bars,
                        &tile.timeframe,
                        plot_w,
                        plot_h,
                    );
                }
            }
            if let Some(mode) = st.drag_mode.clone() {
                match mode {
                    ChartDragMode::Pan {
                        tile_id: tid,
                        start_right_offset,
                        bar_spacing,
                        start_price_range,
                        internal_h,
                        log_scale,
                    } => {
                        if let Some(r) = st.runtimes.get_mut(&tid) {
                            let vis_count =
                                (plot_w as f64 / bar_spacing.max(MIN_BAR_SPACING)).max(MIN_VISIBLE_BARS);
                            r.right_offset = clamp_right_offset(
                                start_right_offset - (d.dx as f64 / bar_spacing.max(MIN_BAR_SPACING)),
                                r.candles.len(),
                                vis_count,
                            );
                            // When auto_scale is OFF (user scaled right axis), pan vertically 1:1 (TradingView `scrollTo`)
                            if let Some((omin, omax)) = start_price_range {
                                let ih = internal_h.max(20.0) as f64;
                                if log_scale {
                                    let lmin = omin.max(1e-8).ln();
                                    let lmax = omax.max(omin * 1.001).ln();
                                    let d_ln = (d.dy as f64 / ih) * (lmax - lmin);
                                    let mult = d_ln.exp();
                                    r.manual_price_range = Some(((omin * mult).max(1e-8), omax * mult));
                                } else {
                                    let dp = (d.dy as f64 / ih) * (omax - omin);
                                    r.manual_price_range = Some((omin + dp, omax + dp));
                                }
                            }
                        }
                        st.maybe_backfill_history(&tid);
                    }
                    ChartDragMode::ScalePriceAxis { .. }
                    | ChartDragMode::ScaleTimeAxis { .. }
                    | ChartDragMode::ResizeVmcPane { .. }
                    | ChartDragMode::ResizeWatchlist { .. } => {}
                    ChartDragMode::EditDrawingHandle {
                        tile_id: tid,
                        drawing_id,
                        handle,
                        orig,
                    } => {
                        let cur = xf.snap_point(display_bars, d.x, d.y, st.magnet);
                        let mut edited = orig;
                        edited.set_handle(handle, cur);
                        edited.updated_at = chrono::Utc::now().timestamp();
                        if let Some(r) = st.runtimes.get_mut(&tid)
                            && let Some(slot) = r.drawings.iter_mut().find(|x| x.id == drawing_id)
                        {
                            *slot = edited;
                        }
                    }
                    ChartDragMode::MoveDrawing {
                        tile_id: tid,
                        drawing_id,
                        orig,
                        start_time,
                        start_price,
                    } => {
                        let cur = xf.snap_point(display_bars, d.x, d.y, MagnetMode::Off);
                        let dt = cur.time - start_time;
                        let dp = cur.price - start_price;
                        let mut moved = orig;
                        moved.translate(dt, dp);
                        moved.updated_at = chrono::Utc::now().timestamp();
                        if let Some(r) = st.runtimes.get_mut(&tid)
                            && let Some(slot) = r.drawings.iter_mut().find(|x| x.id == drawing_id)
                        {
                            *slot = moved;
                        }
                    }
                    ChartDragMode::Brush {
                        tile_id: tid,
                        drawing_id,
                    } => {
                        let cur = xf.snap_point(display_bars, d.x, d.y, MagnetMode::Off);
                        if let Some(r) = st.runtimes.get_mut(&tid)
                            && let Some(slot) = r.drawings.iter_mut().find(|x| x.id == drawing_id)
                            && let DrawingGeometry::Brush { points } = &mut slot.geometry
                        {
                            points.push(cur);
                            slot.updated_at = chrono::Utc::now().timestamp();
                        }
                    }
                }
            }
        }
        Phase::Up => {
            // Support press-drag-release placement for 2-point tools (in addition to click-click!)
            if !d.cancelled()
                && st.drag_mode.is_none()
                && st.draft_tile_id.as_deref() == Some(tile_id)
                && st.draft_points.len() == 1
                && st.active_tool != DrawingTool::Channel
                && d.dx.hypot(d.dy) > 10.0
            {
                let release_pt = xf.snap_point(display_bars, d.x, d.y, st.magnet);
                let pts = std::mem::take(&mut st.draft_points);
                st.draft_tile_id = None;
                if let Some(drw) = build_draft_drawing(
                    &tile.market_key,
                    st.active_tool,
                    &pts,
                    release_pt,
                    &accent_hex,
                    xf.bar_step_sec,
                ) {
                    st.push_drawing(tile_id, drw);
                    st.finish_drawing_placement();
                }
                return;
            }

            if let Some(mode) = st.drag_mode.take() {
                match mode {
                    ChartDragMode::EditDrawingHandle {
                        tile_id: tid,
                        drawing_id,
                        orig,
                        ..
                    }
                    | ChartDragMode::MoveDrawing {
                        tile_id: tid,
                        drawing_id,
                        orig,
                        ..
                    } => {
                        if d.cancelled() {
                            if let Some(r) = st.runtimes.get_mut(&tid)
                                && let Some(slot) = r.drawings.iter_mut().find(|x| x.id == drawing_id)
                            {
                                *slot = orig;
                            }
                        } else if let Some(r) = st.runtimes.get_mut(&tid)
                            && let Some(pos) = r.drawings.iter().position(|x| x.id == drawing_id)
                        {
                            let mut prev_list = r.drawings.clone();
                            prev_list[pos] = orig;
                            r.undo_stack.push(prev_list);
                            r.redo_stack.clear();
                            let drw = r.drawings[pos].clone();
                            let _ = st.db.upsert_drawing(&drw);
                        }
                    }
                    ChartDragMode::Brush {
                        tile_id: tid,
                        drawing_id,
                    } => {
                        if let Some(drw) = st
                            .runtimes
                            .get(&tid)
                            .and_then(|r| r.drawings.iter().find(|x| x.id == drawing_id))
                            .cloned()
                        {
                            let _ = st.db.upsert_drawing(&drw);
                        }
                        st.finish_drawing_placement();
                    }
                    ChartDragMode::Pan { .. }
                    | ChartDragMode::ScalePriceAxis { .. }
                    | ChartDragMode::ScaleTimeAxis { .. }
                    | ChartDragMode::ResizeVmcPane { .. }
                    | ChartDragMode::ResizeWatchlist { .. } => {}
                }
            }
        }
    }
}

/// Returns every draggable control handle `(handle_id, [px_x, px_y])` for a drawing.
pub(crate) fn drawing_handles(
    d: &Drawing,
    candles: &[Candle],
    xf: &ChartTransform,
) -> Vec<(DrawingHandle, [f32; 2])> {
    let pt_px = |p: ChartPoint| [xf.time_to_x(candles, p.time), xf.price_to_y(p.price)];
    match &d.geometry {
        DrawingGeometry::Trendline { p1, p2, .. }
        | DrawingGeometry::Ray { p1, p2 }
        | DrawingGeometry::Extended { p1, p2 }
        | DrawingGeometry::Fib { p1, p2, .. }
        | DrawingGeometry::Rect { p1, p2, .. }
        | DrawingGeometry::Measure { p1, p2 } => {
            vec![(DrawingHandle::P1, pt_px(*p1)), (DrawingHandle::P2, pt_px(*p2))]
        }
        DrawingGeometry::Channel { p1, p2, p3, .. } => vec![
            (DrawingHandle::P1, pt_px(*p1)),
            (DrawingHandle::P2, pt_px(*p2)),
            (DrawingHandle::P3, pt_px(*p3)),
        ],
        DrawingGeometry::HLine { price } => {
            vec![(DrawingHandle::P1, [xf.plot_w * 0.5, xf.price_to_y(*price)])]
        }
        DrawingGeometry::HRay { p1 } => vec![(DrawingHandle::P1, pt_px(*p1))],
        DrawingGeometry::VLine { time } => {
            vec![(DrawingHandle::P1, [xf.time_to_x(candles, *time), xf.plot_h * 0.5])]
        }
        DrawingGeometry::LongPos {
            entry,
            stop_price,
            target_price,
            end_time,
            ..
        }
        | DrawingGeometry::ShortPos {
            entry,
            stop_price,
            target_price,
            end_time,
            ..
        } => {
            let x0 = xf.time_to_x(candles, entry.time);
            let x1 = xf.time_to_x(candles, *end_time).max(x0 + 42.0);
            let xm = (x0 + x1) * 0.5;
            let y_ent = xf.price_to_y(entry.price);
            let y_tgt = xf.price_to_y(*target_price);
            let y_stp = xf.price_to_y(*stop_price);
            vec![
                (DrawingHandle::P1, [x0, y_ent]),
                (DrawingHandle::Target, [xm, y_tgt]),
                (DrawingHandle::Stop, [xm, y_stp]),
                (DrawingHandle::EndEdge, [x1, y_ent]),
            ]
        }
        DrawingGeometry::Frvp {
            start_time,
            end_time,
            ..
        } => {
            let x0 = xf.time_to_x(candles, *start_time);
            let x1 = xf.time_to_x(candles, *end_time);
            vec![
                (DrawingHandle::StartEdge, [x0, xf.plot_h * 0.5]),
                (DrawingHandle::EndEdge, [x1, xf.plot_h * 0.5]),
            ]
        }
        DrawingGeometry::Text { point, .. } => vec![(DrawingHandle::P1, pt_px(*point))],
        DrawingGeometry::Brush { .. } => Vec::new(),
    }
}

/// Checks if pointer `(px, py)` hits any draggable control handle (`12px` radius),
/// checking the currently selected drawing FIRST so endpoints are always easy to grab!
fn hit_test_drawing_handle(
    drawings: &[Drawing],
    selected_id: Option<&str>,
    candles: &[Candle],
    xf: &ChartTransform,
    px: f32,
    py: f32,
) -> Option<(Drawing, DrawingHandle)> {
    const GRAB_R: f32 = 12.0;
    if let Some(sel) = selected_id
        && let Some(d) = drawings
            .iter()
            .find(|x| x.id == sel && x.visible && !x.deleted)
    {
        for (handle, pt) in drawing_handles(d, candles, xf) {
            if (px - pt[0]).hypot(py - pt[1]) <= GRAB_R {
                return Some((d.clone(), handle));
            }
        }
    }
    for d in drawings.iter().rev() {
        if !d.visible || d.deleted {
            continue;
        }
        for (handle, pt) in drawing_handles(d, candles, xf) {
            if (px - pt[0]).hypot(py - pt[1]) <= GRAB_R {
                return Some((d.clone(), handle));
            }
        }
    }
    None
}

fn hit_test_tile_at(st: &AppState, tile_id: &str, px: f32, py: f32) -> Option<Drawing> {
    let tile = st.workspace.tiles.iter().find(|t| t.id == tile_id)?;
    let rt = st.runtimes.get(tile_id)?;
    let axis_w = tile_axis_w(st, tile_id);
    let plot_w = (rt.main_size[0] - axis_w).max(80.0);
    let plot_h = rt.main_size[1].max(60.0);
    let xf = ChartTransform::build(
        &rt.candles,
        rt.bar_spacing,
        rt.right_offset,
        rt.auto_scale,
        rt.manual_price_range,
        tile.log_scale,
        st.workspace.indicators.show_volume_bars,
        &tile.timeframe,
        plot_w,
        plot_h,
    );
    hit_test_drawing(&rt.drawings, &rt.candles, &xf, px, py)
}

fn hit_test_drawing(
    drawings: &[Drawing],
    candles: &[Candle],
    xf: &ChartTransform,
    px: f32,
    py: f32,
) -> Option<Drawing> {
    let pt_px = |p: ChartPoint| [xf.time_to_x(candles, p.time), xf.price_to_y(p.price)];
    for d in drawings.iter().rev() {
        // Allow selecting locked drawings so user can unlock/style/delete via the floating edit bar!
        if !d.visible || d.deleted {
            continue;
        }
        let hit = match &d.geometry {
            DrawingGeometry::Trendline {
                p1,
                p2,
                extend_left,
                extend_right,
            } => {
                let a = pt_px(*p1);
                let b = pt_px(*p2);
                if let Some((sa, sb)) =
                    extend_segment(a, b, *extend_left, *extend_right, xf.plot_w, xf.plot_h)
                {
                    dist_to_segment(px, py, sa[0], sa[1], sb[0], sb[1]) <= 9.0
                } else {
                    false
                }
            }
            DrawingGeometry::Ray { p1, p2 } => {
                let a = pt_px(*p1);
                let b = pt_px(*p2);
                extend_segment(a, b, false, true, xf.plot_w, xf.plot_h)
                    .map(|(sa, sb)| dist_to_segment(px, py, sa[0], sa[1], sb[0], sb[1]) <= 9.0)
                    .unwrap_or(false)
            }
            DrawingGeometry::Extended { p1, p2 } => {
                let a = pt_px(*p1);
                let b = pt_px(*p2);
                extend_segment(a, b, true, true, xf.plot_w, xf.plot_h)
                    .map(|(sa, sb)| dist_to_segment(px, py, sa[0], sa[1], sb[0], sb[1]) <= 9.0)
                    .unwrap_or(false)
            }
            DrawingGeometry::Measure { p1, p2 } => {
                let a = pt_px(*p1);
                let b = pt_px(*p2);
                dist_to_segment(px, py, a[0], a[1], b[0], b[1]) <= 9.0
                    || (px >= a[0].min(b[0]) - 4.0
                        && px <= a[0].max(b[0]) + 4.0
                        && py >= a[1].min(b[1]) - 4.0
                        && py <= a[1].max(b[1]) + 4.0)
            }
            DrawingGeometry::HLine { price } => (py - xf.price_to_y(*price)).abs() <= 8.0,
            DrawingGeometry::HRay { p1 } => {
                let a = pt_px(*p1);
                px >= a[0] - 8.0 && (py - a[1]).abs() <= 8.0
            }
            DrawingGeometry::VLine { time } => (px - xf.time_to_x(candles, *time)).abs() <= 8.0,
            DrawingGeometry::Rect { p1, p2, .. } | DrawingGeometry::Fib { p1, p2, .. } => {
                let a = pt_px(*p1);
                let b = pt_px(*p2);
                px >= a[0].min(b[0]) - 6.0
                    && px <= a[0].max(b[0]) + 6.0
                    && py >= a[1].min(b[1]) - 6.0
                    && py <= a[1].max(b[1]) + 6.0
            }
            DrawingGeometry::Channel { p1, p2, p3, .. } => {
                let a = pt_px(*p1);
                let b = pt_px(*p2);
                let c_pt = pt_px(*p3);
                let dy = c_pt[1] - (a[1] + (b[1] - a[1]) * 0.5);
                let a2 = [a[0], a[1] + dy];
                let b2 = [b[0], b[1] + dy];
                dist_to_segment(px, py, a[0], a[1], b[0], b[1]) <= 10.0
                    || dist_to_segment(px, py, a2[0], a2[1], b2[0], b2[1]) <= 10.0
            }
            DrawingGeometry::LongPos {
                entry,
                stop_price,
                target_price,
                end_time,
                ..
            }
            | DrawingGeometry::ShortPos {
                entry,
                stop_price,
                target_price,
                end_time,
                ..
            } => {
                let x0 = xf.time_to_x(candles, entry.time);
                let x1 = xf.time_to_x(candles, *end_time).max(x0 + 42.0);
                let ylo = xf.price_to_y(stop_price.max(*target_price));
                let yhi = xf.price_to_y(stop_price.min(*target_price));
                px >= x0 - 4.0 && px <= x1 + 4.0 && py >= ylo - 4.0 && py <= yhi + 4.0
            }
            DrawingGeometry::Frvp {
                start_time,
                end_time,
                ..
            } => {
                let x0 = xf.time_to_x(candles, (*start_time).min(*end_time));
                let x1 = xf.time_to_x(candles, (*start_time).max(*end_time));
                (px - x0).abs() <= 10.0
                    || (px - x1).abs() <= 10.0
                    || (px >= x0 && px <= x1 && (py - xf.plot_h * 0.5).abs() <= 40.0)
            }
            DrawingGeometry::Brush { points } => points.windows(2).any(|w| {
                let a = pt_px(w[0]);
                let b = pt_px(w[1]);
                dist_to_segment(px, py, a[0], a[1], b[0], b[1]) <= 8.0
            }),
            DrawingGeometry::Text { point, .. } => {
                let a = pt_px(*point);
                (px - a[0]).hypot(py - a[1]) <= 32.0
            }
        };
        if hit {
            return Some(d.clone());
        }
    }
    None
}

/// Exact TradingView right-axis candle close countdown timer (`MM:SS`, `HH:MM:SS`, or `Xd HH:MM`)
/// supporting EVERY native timeframe (`1m`..`1M`) AND EVERY custom timeframe (`2m`, `7m`, `45m`, `3h`, `5d`, etc.)!
pub(crate) fn candle_countdown_label(
    last_bar_time: i64,
    timeframe: &str,
    bar_step_sec: i64,
    provider: ProviderId,
    demo_mode: bool,
) -> Option<String> {
    candle_countdown_label_at(
        last_bar_time,
        timeframe,
        bar_step_sec,
        provider,
        Utc::now().timestamp(),
        demo_mode,
    )
}

pub(crate) fn candle_countdown_label_at(
    last_bar_time: i64,
    timeframe: &str,
    bar_step_sec: i64,
    provider: ProviderId,
    now: i64,
    demo_mode: bool,
) -> Option<String> {
    if bar_step_sec <= 0 {
        return None;
    }
    let rem = if demo_mode {
        // Deterministic realistic countdown for headless snapshots
        if bar_step_sec >= 86_400 {
            bar_step_sec / 2 + 137
        } else if bar_step_sec >= 3600 {
            bar_step_sec / 2 + 137
        } else {
            (bar_step_sec / 2 + 12).min(bar_step_sec - 1).max(1)
        }
    } else {
        // Only hide countdown on TradFi equities (Yahoo) when the session is actually closed
        if provider == ProviderId::Yahoo && now > last_bar_time + bar_step_sec * 3 {
            return None;
        }
        // For ALL 24/7 markets (Strike, OKX, Hyperliquid, Kraken, Coinbase, KuCoin, dYdX, DEXs)
        // and active Yahoo sessions, compute exact UTC close time for ANY standard or custom timeframe!
        let close_at = next_bar_close(now, timeframe).unwrap_or_else(|| {
            ((now.div_euclid(bar_step_sec)) + 1) * bar_step_sec
        });
        (close_at - now).max(1)
    };

    if rem >= 86_400 {
        let days = rem / 86_400;
        let hrs = (rem % 86_400) / 3600;
        let mins = (rem % 3600) / 60;
        Some(format!("{days}d {hrs:02}:{mins:02}"))
    } else if rem >= 3600 {
        let hrs = rem / 3600;
        let mins = (rem % 3600) / 60;
        let secs = rem % 60;
        Some(format!("{hrs:02}:{mins:02}:{secs:02}"))
    } else {
        let mins = rem / 60;
        let secs = rem % 60;
        Some(format!("{mins:02}:{secs:02}"))
    }
}

fn nice_price_ticks(min_v: f64, max_v: f64, count: usize) -> Vec<f64> {
    let span = max_v - min_v;
    if !span.is_finite() || span <= 0.0 {
        return Vec::new();
    }
    let raw = span / count.max(2) as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let norm = raw / mag;
    let step = if norm <= 1.5 {
        1.0
    } else if norm <= 3.0 {
        2.0
    } else if norm <= 7.0 {
        5.0
    } else {
        10.0
    } * mag;

    let first = (min_v / step).ceil() * step;
    let mut out = Vec::new();
    let mut v = first;
    while v < max_v && out.len() < 24 {
        out.push(v);
        v += step;
    }
    out
}

fn format_axis_time_smart(ts: i64, tf: &str, is_day_boundary: bool) -> (String, bool) {
    let Some(dt) = DateTime::<Utc>::from_timestamp(ts, 0) else {
        return (String::new(), false);
    };
    if tf.ends_with('d') || tf.ends_with('w') || tf.ends_with('M') {
        (dt.format("%b %d").to_string(), false)
    } else if is_day_boundary {
        (dt.format("%b %d").to_string(), true)
    } else {
        (dt.format("%H:%M").to_string(), false)
    }
}

fn format_crosshair_time(ts: i64) -> String {
    let Some(dt) = DateTime::<Utc>::from_timestamp(ts, 0) else {
        return String::new();
    };
    dt.format("%b %d %H:%M").to_string()
}

/// Renders a crisp scannable GPU QR code (`Shape::rect` modules) for Desktop ↔ Android pairing!
pub fn qr_code_view(payload: &str, size: f32) -> El {
    let mut sh = Shape::new();
    if let Ok(code) = qrcode::QrCode::new(payload.as_bytes()) {
        let width = code.width();
        let quiet = 3usize;
        let total = width + quiet * 2;
        let cell = size / total as f32;
        sh = sh.rounded_rect([0.0, 0.0, size, size], 8.0, Color::WHITE);
        sh = sh.stroke_with(
            vec![[0.5, 0.5], [size - 0.5, 0.5], [size - 0.5, size - 0.5], [0.5, size - 0.5]],
            true,
            1.0,
            LineCap::Butt,
            c("#CBD5E1"),
        );
        for y in 0..width {
            for x in 0..width {
                if code[(x, y)] == qrcode::Color::Dark {
                    sh = sh.rect(
                        [
                            (x + quiet) as f32 * cell,
                            (y + quiet) as f32 * cell,
                            cell + 0.15,
                            cell + 0.15,
                        ],
                        c("#0B0E14"),
                    );
                }
            }
        }
    }
    canvas(sh).size(size, size)
}

#[allow(dead_code)]
fn _keep_imports_used() {
    let _ = Align::Center;
    let _ = format_compact(1.0);
}
