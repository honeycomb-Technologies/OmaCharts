use crate::chart_render::{
    ChartTransform, draw_dashed_line, draw_dot, fill_zero_wave, handle_chart_wheel,
    handle_chart_zoom, handle_oscillator_drag,
};
use crate::icons::{icon_close_sm, icon_gear};
use crate::state::{AppState, TileRuntime, fit_tile_viewport};
use crate::theme::{OmaTheme, c, contrast_fg};
use omacharts_core::db::TileState;
use omacharts_core::types::{Candle, CandleStyle, compute_heikin_ashi, format_compact, format_price};
use rune::{
    Color, Cursor, Cx, Drag, El, LineCap, PointerEvent, Shape, Spring, TextStyle, Tx, WheelEvent,
    canvas, el, row, text,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtraOscKind {
    Rsi,
    Macd,
    StochRsi,
    Squeeze,
    Atr,
    Adx,
    Cvd,
}

impl ExtraOscKind {
    pub fn id(self) -> &'static str {
        match self {
            ExtraOscKind::Rsi => "rsi",
            ExtraOscKind::Macd => "macd",
            ExtraOscKind::StochRsi => "stochrsi",
            ExtraOscKind::Squeeze => "squeeze",
            ExtraOscKind::Atr => "atr",
            ExtraOscKind::Adx => "adx",
            ExtraOscKind::Cvd => "cvd",
        }
    }
}

/// Returns all currently enabled extra oscillator sub-panes (excluding VMC Cipher B which has its own rich pane).
pub fn enabled_extra_oscillators(s: &AppState) -> Vec<ExtraOscKind> {
    let ind = &s.workspace.indicators;
    let mut out = Vec::new();
    if ind.rsi_pane.enabled {
        out.push(ExtraOscKind::Rsi);
    }
    if ind.macd.enabled {
        out.push(ExtraOscKind::Macd);
    }
    if ind.stoch_rsi_pane.enabled {
        out.push(ExtraOscKind::StochRsi);
    }
    if ind.squeeze.enabled {
        out.push(ExtraOscKind::Squeeze);
    }
    if ind.atr.enabled {
        out.push(ExtraOscKind::Atr);
    }
    if ind.adx.enabled {
        out.push(ExtraOscKind::Adx);
    }
    if ind.cvd.enabled {
        out.push(ExtraOscKind::Cvd);
    }
    out
}

/// Renders any of the 7 additional TradingView oscillator sub-panes (RSI, MACD, StochRSI,
/// Squeeze Momentum, ATR, ADX/DMI, CVD) pixel-aligned with the Main Price Pane.
pub fn build_extra_osc_pane(
    s: &AppState,
    cx: &Cx<AppState>,
    tile: &TileState,
    rt_opt: Option<&TileRuntime>,
    kind: ExtraOscKind,
    axis_w: f32,
    pane_grow: f32,
) -> El {
    let t = &s.theme;
    let pane_key = format!("osc-{}-{}", kind.id(), tile.id);
    let Some(rt) = rt_opt else {
        return el().key(pane_key).w_full().grow(pane_grow).min_h(72.0).fill(t.bg);
    };

    let live_sz = cx
        .layout_size(&pane_key)
        .unwrap_or([rt.main_size[0].max(260.0), 130.0]);
    let total_w = live_sz[0].max(200.0);
    let total_h = live_sz[1].max(72.0);
    let plot_w = (total_w - axis_w).max(80.0);
    let plot_h = total_h;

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
    let n = rt.candles.len();
    let p0 = vis_i0.saturating_sub(2).min(n.saturating_sub(1));
    let p1 = (vis_i1 + 2).min(n.saturating_sub(1));

    let hovered_idx = rt
        .hover_main
        .and_then(|[hx, _]| {
            if hx >= 0.0 && hx <= plot_w && n > 0 {
                let idx = xf.x_to_idx(hx).round() as isize;
                if idx >= 0 && (idx as usize) < n {
                    return Some(idx as usize);
                }
            }
            None
        })
        .or_else(|| n.checked_sub(1));

    let mut sh = Shape::new();
    let mut axis_labels: Vec<El> = Vec::new();
    let mono_9 = TextStyle::new(9.5, 500.0).mono();

    // Right axis vertical divider
    sh = sh.line([plot_w, 0.0], [plot_w, plot_h], 1.0, LineCap::Butt, t.border);

    let hud_str = match kind {
        ExtraOscKind::Rsi => render_rsi(
            s, t, rt, &xf, plot_w, plot_h, p0, p1, hovered_idx, mono_9, &mut sh, &mut axis_labels,
        ),
        ExtraOscKind::Macd => render_macd(
            s, t, rt, &xf, plot_w, plot_h, p0, p1, hovered_idx, mono_9, &mut sh, &mut axis_labels,
        ),
        ExtraOscKind::StochRsi => render_stoch_rsi(
            s, t, rt, &xf, plot_w, plot_h, p0, p1, hovered_idx, mono_9, &mut sh, &mut axis_labels,
        ),
        ExtraOscKind::Squeeze => render_squeeze(
            t, rt, &xf, plot_w, plot_h, p0, p1, hovered_idx, mono_9, &mut sh, &mut axis_labels,
        ),
        ExtraOscKind::Atr => render_atr(
            s, t, rt, &xf, plot_w, plot_h, p0, p1, hovered_idx, mono_9, &mut sh, &mut axis_labels,
        ),
        ExtraOscKind::Adx => render_adx(
            s, t, rt, &xf, plot_w, plot_h, p0, p1, hovered_idx, mono_9, &mut sh, &mut axis_labels,
        ),
        ExtraOscKind::Cvd => render_cvd(
            t, rt, &xf, plot_w, plot_h, p0, p1, hovered_idx, mono_9, &mut sh, &mut axis_labels,
        ),
    };

    // Synchronized vertical crosshair line
    if let Some([hx, _]) = rt.hover_main
        && hx >= 0.0
        && hx <= plot_w
    {
        sh = draw_dashed_line(
            sh,
            [hx, 0.0],
            [hx, plot_h],
            0.75,
            3.0,
            3.0,
            t.crosshair.alpha(0.6),
        );
    }

    let tid_move = tile.id.clone();
    let tid_hover = tile.id.clone();
    let tid_wheel = tile.id.clone();
    let tid_mag = tile.id.clone();
    let tid_drag = tile.id.clone();
    let tid_dbl = tile.id.clone();

    el()
        .key(pane_key.clone())
        .instant_changes()
        .motion(Spring::NONE)
        .w_full()
        .grow(pane_grow)
        .shrink()
        .min_h(52.0)
        .fill(t.bg)
        .clip_soft(0.0)
        .cursor(Cursor::Crosshair)
        .on_pointer_move_local(move |st: &mut AppState, p: PointerEvent, tx: &mut Tx| {
            tx.instant();
            if let Some(r) = st.runtimes.get_mut(&tid_move) {
                r.hover_main = Some([p.x, -10.0]);
            }
        })
        .on_hover_change(move |st: &mut AppState, inside: bool, tx: &mut Tx| {
            tx.instant();
            if !inside
                && let Some(r) = st.runtimes.get_mut(&tid_hover)
                && r.hover_main.map(|m| m[1] < 0.0).unwrap_or(false)
            {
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
                .key(format!("{pane_key}-canvas"))
                .w_full()
                .h_full(),
        )
        .children(axis_labels)
        .child(
            row()
                .key(format!("{pane_key}-hud"))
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
                .child(
                    text(hud_str)
                        .font(TextStyle::new(10.0, 600.0).mono())
                        .color(t.text_muted),
                )
                .child(
                    el()
                        .key(format!("{pane_key}-hud-cfg"))
                        .size(18.0, 18.0)
                        .center()
                        .radius(3.0)
                        .hover_fill(t.surface_alt)
                        .cursor(Cursor::Pointer)
                        .child(icon_gear(t.text_muted))
                        .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                            tx.instant();
                            st.open_indicators_modal(Some(kind.id()));
                        }),
                )
                .child(
                    el()
                        .key(format!("{pane_key}-hud-rm"))
                        .size(18.0, 18.0)
                        .center()
                        .radius(3.0)
                        .hover_fill(t.bear.alpha(0.18))
                        .cursor(Cursor::Pointer)
                        .child(icon_close_sm(t.text_dim))
                        .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                            tx.instant();
                            match kind {
                                ExtraOscKind::Rsi => st.workspace.indicators.rsi_pane.enabled = false,
                                ExtraOscKind::Macd => st.workspace.indicators.macd.enabled = false,
                                ExtraOscKind::StochRsi => st.workspace.indicators.stoch_rsi_pane.enabled = false,
                                ExtraOscKind::Squeeze => st.workspace.indicators.squeeze.enabled = false,
                                ExtraOscKind::Atr => st.workspace.indicators.atr.enabled = false,
                                ExtraOscKind::Adx => st.workspace.indicators.adx.enabled = false,
                                ExtraOscKind::Cvd => st.workspace.indicators.cvd.enabled = false,
                            }
                            st.recompute_all_indicators();
                        }),
                ),
        )
}

fn push_axis_pill(
    axis_labels: &mut Vec<El>,
    key: &str,
    plot_w: f32,
    plot_h: f32,
    y: f32,
    bg: Color,
    label: String,
) {
    axis_labels.push(
        el()
            .key(key.to_string())
            .absolute(plot_w + 2.0, (y - 7.0).clamp(2.0, plot_h - 15.0))
            .px(4.0)
            .py(1.0)
            .radius(3.0)
            .fill(bg)
            .child(
                text(label)
                    .font(TextStyle::new(9.0, 700.0).mono())
                    .color(contrast_fg(bg)),
            ),
    );
}

fn stroke_opt_series(
    mut sh: Shape,
    series: &[Option<f64>],
    p0: usize,
    p1: usize,
    xf: &ChartTransform,
    plot_w: f32,
    v_to_y: &impl Fn(f64) -> f32,
    width: f32,
    color: Color,
) -> Shape {
    if series.is_empty() || p0 > p1 {
        return sh;
    }
    let mut pts: Vec<[f32; 2]> = Vec::new();
    for i in p0..=p1.min(series.len() - 1) {
        if let Some(v) = series[i].filter(|x| x.is_finite()) {
            pts.push([xf.idx_to_x(i as f64).clamp(0.0, plot_w), v_to_y(v)]);
        } else if pts.len() >= 2 {
            sh = sh.stroke(std::mem::take(&mut pts), width, color);
        } else {
            pts.clear();
        }
    }
    if pts.len() >= 2 {
        sh = sh.stroke(pts, width, color);
    }
    sh
}

#[allow(clippy::too_many_arguments)]
fn render_rsi(
    s: &AppState,
    t: &OmaTheme,
    rt: &TileRuntime,
    xf: &ChartTransform,
    plot_w: f32,
    plot_h: f32,
    p0: usize,
    p1: usize,
    hovered_idx: Option<usize>,
    mono_9: TextStyle,
    sh: &mut Shape,
    axis_labels: &mut Vec<El>,
) -> String {
    let cfg = &s.workspace.indicators.rsi_pane;
    let v_to_y = |v: f64| -> f32 {
        let f = (v.clamp(0.0, 100.0)) / 100.0;
        let pad = 8.0_f32;
        pad + ((1.0 - f) * (plot_h - pad * 2.0).max(10.0) as f64) as f32
    };

    let y70 = v_to_y(70.0);
    let y50 = v_to_y(50.0);
    let y30 = v_to_y(30.0);
    *sh = sh.clone().rect([0.0, y70, plot_w, (y30 - y70).max(1.0)], t.accent.alpha(0.08));
    *sh = draw_dashed_line(sh.clone(), [0.0, y70], [plot_w, y70], 0.8, 3.0, 3.0, t.border_strong);
    *sh = draw_dashed_line(sh.clone(), [0.0, y50], [plot_w, y50], 0.6, 2.0, 4.0, t.border);
    *sh = draw_dashed_line(sh.clone(), [0.0, y30], [plot_w, y30], 0.8, 3.0, 3.0, t.border_strong);

    for (val, lbl) in [(70.0, "70"), (50.0, "50"), (30.0, "30")] {
        axis_labels.push(
            text(lbl)
                .key(format!("rsi-t-{lbl}"))
                .font(mono_9)
                .color(t.text_dim)
                .absolute(plot_w + 6.0, (v_to_y(val) - 5.5).clamp(2.0, plot_h - 12.0)),
        );
    }

    *sh = stroke_opt_series(sh.clone(), &rt.rsi_pane.ma, p0, p1, xf, plot_w, &v_to_y, 1.2, c("#FACC15"));
    *sh = stroke_opt_series(sh.clone(), &rt.rsi_pane.rsi, p0, p1, xf, plot_w, &v_to_y, 1.6, t.accent);

    if let Some(Some(last_r)) = rt.rsi_pane.rsi.last() {
        push_axis_pill(axis_labels, "rsi-pill", plot_w, plot_h, v_to_y(*last_r), t.accent, format!("{last_r:.1}"));
    }

    let r_s = hovered_idx
        .and_then(|i| rt.rsi_pane.rsi.get(i).copied().flatten())
        .map(|v| format!("{v:.2}"))
        .unwrap_or_else(|| "—".into());
    let m_s = hovered_idx
        .and_then(|i| rt.rsi_pane.ma.get(i).copied().flatten())
        .map(|v| format!("{v:.2}"))
        .unwrap_or_else(|| "—".into());
    format!("RSI({}) {r_s}  SMA({}) {m_s}", cfg.period, cfg.ma_period)
}

#[allow(clippy::too_many_arguments)]
fn render_macd(
    s: &AppState,
    t: &OmaTheme,
    rt: &TileRuntime,
    xf: &ChartTransform,
    plot_w: f32,
    plot_h: f32,
    p0: usize,
    p1: usize,
    hovered_idx: Option<usize>,
    mono_9: TextStyle,
    sh: &mut Shape,
    axis_labels: &mut Vec<El>,
) -> String {
    let cfg = &s.workspace.indicators.macd;
    let m = &rt.macd;
    let mut max_abs = 1e-9_f64;
    if !m.macd.is_empty() && p0 <= p1 {
        for i in p0..=p1.min(m.macd.len() - 1) {
            for v in [m.macd[i], m.signal[i], m.hist[i]].into_iter().flatten() {
                max_abs = max_abs.max(v.abs());
            }
        }
    }
    let lim = max_abs * 1.15;
    let v_to_y = |v: f64| -> f32 {
        let f = ((v / lim).clamp(-1.0, 1.0) + 1.0) * 0.5;
        let pad = 10.0_f32;
        pad + ((1.0 - f) * (plot_h - pad * 2.0).max(10.0) as f64) as f32
    };
    let y0 = v_to_y(0.0);
    *sh = sh.clone().line([0.0, y0], [plot_w, y0], 0.8, LineCap::Butt, t.border_strong);
    axis_labels.push(
        text("0")
            .key("macd-t-0")
            .font(mono_9)
            .color(t.text_dim)
            .absolute(plot_w + 6.0, (y0 - 5.5).clamp(2.0, plot_h - 12.0)),
    );

    // 4-color TradingView MACD histogram
    let bw = ((xf.bar_spacing as f32) * 0.65).clamp(1.2, 12.0);
    if !m.hist.is_empty() && p0 <= p1 {
        for i in p0..=p1.min(m.hist.len() - 1) {
            let Some(h) = m.hist[i] else { continue };
            let prev = i.checked_sub(1).and_then(|j| m.hist[j]).unwrap_or(0.0);
            let x = xf.idx_to_x(i as f64);
            if x < -bw || x > plot_w + bw {
                continue;
            }
            let col_h = if h >= 0.0 {
                if h >= prev { t.bull } else { t.bull.alpha(0.45) }
            } else if h <= prev {
                t.bear
            } else {
                t.bear.alpha(0.45)
            };
            let yh = v_to_y(h);
            let top = yh.min(y0);
            let hh = (yh - y0).abs().max(1.0);
            *sh = sh.clone().rect([(x - bw * 0.5).clamp(0.0, plot_w), top, bw, hh], col_h);
        }
    }

    *sh = stroke_opt_series(sh.clone(), &m.macd, p0, p1, xf, plot_w, &v_to_y, 1.5, c("#38BDF8"));
    *sh = stroke_opt_series(sh.clone(), &m.signal, p0, p1, xf, plot_w, &v_to_y, 1.35, c("#FB923C"));

    if let Some(Some(last_m)) = m.macd.last() {
        push_axis_pill(axis_labels, "macd-pill", plot_w, plot_h, v_to_y(*last_m), c("#38BDF8"), format!("{last_m:.4}"));
    }

    let fmt = |v: Option<f64>| v.map(|x| format!("{x:.5}")).unwrap_or_else(|| "—".into());
    let mv = hovered_idx.and_then(|i| m.macd.get(i).copied().flatten());
    let sv = hovered_idx.and_then(|i| m.signal.get(i).copied().flatten());
    let hv = hovered_idx.and_then(|i| m.hist.get(i).copied().flatten());
    format!(
        "MACD({},{},{})  {}  Sig {}  Hist {}",
        cfg.fast_len,
        cfg.slow_len,
        cfg.signal_len,
        fmt(mv),
        fmt(sv),
        fmt(hv)
    )
}

#[allow(clippy::too_many_arguments)]
fn render_stoch_rsi(
    s: &AppState,
    t: &OmaTheme,
    rt: &TileRuntime,
    xf: &ChartTransform,
    plot_w: f32,
    plot_h: f32,
    p0: usize,
    p1: usize,
    hovered_idx: Option<usize>,
    mono_9: TextStyle,
    sh: &mut Shape,
    axis_labels: &mut Vec<El>,
) -> String {
    let cfg = &s.workspace.indicators.stoch_rsi_pane;
    let v_to_y = |v: f64| -> f32 {
        let f = v.clamp(0.0, 100.0) / 100.0;
        let pad = 8.0_f32;
        pad + ((1.0 - f) * (plot_h - pad * 2.0).max(10.0) as f64) as f32
    };
    let y80 = v_to_y(80.0);
    let y20 = v_to_y(20.0);
    *sh = sh.clone().rect([0.0, y80, plot_w, (y20 - y80).max(1.0)], t.accent.alpha(0.07));
    *sh = draw_dashed_line(sh.clone(), [0.0, y80], [plot_w, y80], 0.8, 3.0, 3.0, t.border_strong);
    *sh = draw_dashed_line(sh.clone(), [0.0, y20], [plot_w, y20], 0.8, 3.0, 3.0, t.border_strong);
    for (val, lbl) in [(80.0, "80"), (20.0, "20")] {
        axis_labels.push(
            text(lbl)
                .key(format!("srsi-t-{lbl}"))
                .font(mono_9)
                .color(t.text_dim)
                .absolute(plot_w + 6.0, (v_to_y(val) - 5.5).clamp(2.0, plot_h - 12.0)),
        );
    }

    *sh = stroke_opt_series(sh.clone(), &rt.stoch_rsi_pane.k, p0, p1, xf, plot_w, &v_to_y, 1.5, c("#22D3EE"));
    *sh = stroke_opt_series(sh.clone(), &rt.stoch_rsi_pane.d, p0, p1, xf, plot_w, &v_to_y, 1.35, c("#FB923C"));

    if let Some(Some(last_k)) = rt.stoch_rsi_pane.k.last() {
        push_axis_pill(axis_labels, "srsi-pill", plot_w, plot_h, v_to_y(*last_k), c("#22D3EE"), format!("{last_k:.1}"));
    }
    let ks = hovered_idx
        .and_then(|i| rt.stoch_rsi_pane.k.get(i).copied().flatten())
        .map(|v| format!("{v:.1}"))
        .unwrap_or_else(|| "—".into());
    let ds = hovered_idx
        .and_then(|i| rt.stoch_rsi_pane.d.get(i).copied().flatten())
        .map(|v| format!("{v:.1}"))
        .unwrap_or_else(|| "—".into());
    format!(
        "Stoch RSI({},{},{},{})  K {ks}  D {ds}",
        cfg.rsi_len, cfg.stoch_len, cfg.smooth_k, cfg.smooth_d
    )
}

#[allow(clippy::too_many_arguments)]
fn render_squeeze(
    t: &OmaTheme,
    rt: &TileRuntime,
    xf: &ChartTransform,
    plot_w: f32,
    plot_h: f32,
    p0: usize,
    p1: usize,
    hovered_idx: Option<usize>,
    mono_9: TextStyle,
    sh: &mut Shape,
    axis_labels: &mut Vec<El>,
) -> String {
    let sq = &rt.squeeze;
    let mut max_abs = 1e-9_f64;
    if !sq.val.is_empty() && p0 <= p1 {
        for i in p0..=p1.min(sq.val.len() - 1) {
            if let Some(v) = sq.val[i] {
                max_abs = max_abs.max(v.abs());
            }
        }
    }
    let lim = max_abs * 1.18;
    let v_to_y = |v: f64| -> f32 {
        let f = ((v / lim).clamp(-1.0, 1.0) + 1.0) * 0.5;
        let pad = 10.0_f32;
        pad + ((1.0 - f) * (plot_h - pad * 2.0).max(10.0) as f64) as f32
    };
    let y0 = v_to_y(0.0);
    *sh = sh.clone().line([0.0, y0], [plot_w, y0], 0.8, LineCap::Butt, t.border);
    axis_labels.push(
        text("0")
            .key("sqz-t-0")
            .font(mono_9)
            .color(t.text_dim)
            .absolute(plot_w + 6.0, (y0 - 5.5).clamp(2.0, plot_h - 12.0)),
    );

    let bw = ((xf.bar_spacing as f32) * 0.72).clamp(1.4, 14.0);
    if !sq.val.is_empty() && p0 <= p1 {
        for i in p0..=p1.min(sq.val.len() - 1) {
            let Some(v) = sq.val[i] else { continue };
            let prev = i.checked_sub(1).and_then(|j| sq.val[j]).unwrap_or(0.0);
            let x = xf.idx_to_x(i as f64);
            if x < -bw || x > plot_w + bw {
                continue;
            }
            let col_b = if v >= 0.0 {
                if v > prev { c("#22D3EE") } else { c("#1D4ED8") }
            } else if v < prev {
                c("#EF4444")
            } else {
                c("#FACC15")
            };
            let yv = v_to_y(v);
            let top = yv.min(y0);
            let hh = (yv - y0).abs().max(1.2);
            *sh = sh.clone().rect([(x - bw * 0.5).clamp(0.0, plot_w), top, bw, hh], col_b);

            // Zero-line squeeze state dot: red/amber = Squeeze ON (compression), green = Fired!
            let dot_col = if *sq.sqz_on.get(i).unwrap_or(&false) {
                c("#EF4444")
            } else {
                c("#22C55E")
            };
            if x >= 1.0 && x <= plot_w - 1.0 {
                *sh = draw_dot(sh.clone(), x, y0, 2.0, dot_col, t.bg);
            }
        }
    }

    let cur_v = hovered_idx.and_then(|i| sq.val.get(i).copied().flatten());
    let cur_on = hovered_idx.and_then(|i| sq.sqz_on.get(i).copied()).unwrap_or(false);
    if let Some(Some(lv)) = sq.val.last() {
        let col_p = if *lv >= 0.0 { c("#22D3EE") } else { c("#EF4444") };
        push_axis_pill(axis_labels, "sqz-pill", plot_w, plot_h, v_to_y(*lv), col_p, format!("{lv:.4}"));
    }
    let state = if cur_on { "SQUEEZE ON" } else { "RELEASED" };
    let vs = cur_v.map(|v| format!("{v:.5}")).unwrap_or_else(|| "—".into());
    format!("Squeeze Momentum  {vs}  [{state}]")
}

#[allow(clippy::too_many_arguments)]
fn render_atr(
    s: &AppState,
    t: &OmaTheme,
    rt: &TileRuntime,
    xf: &ChartTransform,
    plot_w: f32,
    plot_h: f32,
    p0: usize,
    p1: usize,
    hovered_idx: Option<usize>,
    mono_9: TextStyle,
    sh: &mut Shape,
    axis_labels: &mut Vec<El>,
) -> String {
    let cfg = &s.workspace.indicators.atr;
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    if !rt.atr_pane.is_empty() && p0 <= p1 {
        for i in p0..=p1.min(rt.atr_pane.len() - 1) {
            if let Some(v) = rt.atr_pane[i] {
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
    }
    if !lo.is_finite() || !hi.is_finite() || hi <= lo {
        lo = 0.0;
        hi = 1.0;
    }
    let span = (hi - lo).max(1e-12);
    let v_to_y = |v: f64| -> f32 {
        let f = ((v - lo) / span).clamp(0.0, 1.0);
        let pad = 10.0_f32;
        pad + ((1.0 - f) * (plot_h - pad * 2.0).max(10.0) as f64) as f32
    };
    let mid = (lo + hi) * 0.5;
    *sh = draw_dashed_line(sh.clone(), [0.0, v_to_y(mid)], [plot_w, v_to_y(mid)], 0.6, 3.0, 3.0, t.border);
    axis_labels.push(
        text(format_price(mid, 5))
            .key("atr-t-mid")
            .font(mono_9)
            .color(t.text_dim)
            .absolute(plot_w + 6.0, (v_to_y(mid) - 5.5).clamp(2.0, plot_h - 12.0)),
    );

    *sh = stroke_opt_series(sh.clone(), &rt.atr_pane, p0, p1, xf, plot_w, &v_to_y, 1.6, c("#F43F5E"));
    if let Some(Some(la)) = rt.atr_pane.last() {
        push_axis_pill(axis_labels, "atr-pill", plot_w, plot_h, v_to_y(*la), c("#F43F5E"), format_price(*la, 5));
    }
    let vs = hovered_idx
        .and_then(|i| rt.atr_pane.get(i).copied().flatten())
        .map(|v| format_price(v, 5))
        .unwrap_or_else(|| "—".into());
    format!("ATR({})  {vs}", cfg.period)
}

#[allow(clippy::too_many_arguments)]
fn render_adx(
    s: &AppState,
    t: &OmaTheme,
    rt: &TileRuntime,
    xf: &ChartTransform,
    plot_w: f32,
    plot_h: f32,
    p0: usize,
    p1: usize,
    hovered_idx: Option<usize>,
    mono_9: TextStyle,
    sh: &mut Shape,
    axis_labels: &mut Vec<El>,
) -> String {
    let cfg = &s.workspace.indicators.adx;
    let v_to_y = |v: f64| -> f32 {
        let f = (v.clamp(0.0, 80.0)) / 80.0;
        let pad = 8.0_f32;
        pad + ((1.0 - f) * (plot_h - pad * 2.0).max(10.0) as f64) as f32
    };
    let y25 = v_to_y(25.0);
    *sh = draw_dashed_line(sh.clone(), [0.0, y25], [plot_w, y25], 0.8, 3.0, 3.0, t.border_strong);
    for (val, lbl) in [(50.0, "50"), (25.0, "25")] {
        axis_labels.push(
            text(lbl)
                .key(format!("adx-t-{lbl}"))
                .font(mono_9)
                .color(t.text_dim)
                .absolute(plot_w + 6.0, (v_to_y(val) - 5.5).clamp(2.0, plot_h - 12.0)),
        );
    }

    *sh = stroke_opt_series(sh.clone(), &rt.adx.di_plus, p0, p1, xf, plot_w, &v_to_y, 1.25, t.bull);
    *sh = stroke_opt_series(sh.clone(), &rt.adx.di_minus, p0, p1, xf, plot_w, &v_to_y, 1.25, t.bear);
    *sh = stroke_opt_series(sh.clone(), &rt.adx.adx, p0, p1, xf, plot_w, &v_to_y, 1.75, c("#FACC15"));

    if let Some(Some(la)) = rt.adx.adx.last() {
        push_axis_pill(axis_labels, "adx-pill", plot_w, plot_h, v_to_y(*la), c("#FACC15"), format!("{la:.1}"));
    }
    let fmt = |v: Option<f64>| v.map(|x| format!("{x:.1}")).unwrap_or_else(|| "—".into());
    let av = hovered_idx.and_then(|i| rt.adx.adx.get(i).copied().flatten());
    let pv = hovered_idx.and_then(|i| rt.adx.di_plus.get(i).copied().flatten());
    let mv = hovered_idx.and_then(|i| rt.adx.di_minus.get(i).copied().flatten());
    format!("ADX({}) {}  DI+ {}  DI- {}", cfg.period, fmt(av), fmt(pv), fmt(mv))
}

#[allow(clippy::too_many_arguments)]
fn render_cvd(
    t: &OmaTheme,
    rt: &TileRuntime,
    xf: &ChartTransform,
    plot_w: f32,
    plot_h: f32,
    p0: usize,
    p1: usize,
    hovered_idx: Option<usize>,
    mono_9: TextStyle,
    sh: &mut Shape,
    axis_labels: &mut Vec<El>,
) -> String {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    let mut pts: Vec<(f32, f64)> = Vec::new();
    // Anchor CVD baseline to start of visible range so delta swings stay centered & legible
    let base = rt.cvd.cvd.get(p0).copied().flatten().unwrap_or(0.0);
    if !rt.cvd.cvd.is_empty() && p0 <= p1 {
        for i in p0..=p1.min(rt.cvd.cvd.len() - 1) {
            if let Some(v) = rt.cvd.cvd[i] {
                let rel = v - base;
                lo = lo.min(rel);
                hi = hi.max(rel);
                pts.push((xf.idx_to_x(i as f64).clamp(0.0, plot_w), rel));
            }
        }
    }
    if !lo.is_finite() || !hi.is_finite() || (hi - lo).abs() < 1e-9 {
        lo = -1.0;
        hi = 1.0;
    }
    let lo = lo.min(0.0);
    let hi = hi.max(0.0);
    let span = (hi - lo).max(1e-9);
    let v_to_y = |v: f64| -> f32 {
        let f = ((v - lo) / span).clamp(0.0, 1.0);
        let pad = 10.0_f32;
        pad + ((1.0 - f) * (plot_h - pad * 2.0).max(10.0) as f64) as f32
    };
    let y0 = v_to_y(0.0);
    *sh = draw_dashed_line(sh.clone(), [0.0, y0], [plot_w, y0], 0.8, 3.0, 3.0, t.border_strong);
    axis_labels.push(
        text("0")
            .key("cvd-t-0")
            .font(mono_9)
            .color(t.text_dim)
            .absolute(plot_w + 6.0, (y0 - 5.5).clamp(2.0, plot_h - 12.0)),
    );

    *sh = fill_zero_wave(
        sh.clone(),
        &pts,
        y0,
        &v_to_y,
        t.bull.alpha(0.32),
        t.bear.alpha(0.32),
    );
    let stroke_pts: Vec<[f32; 2]> = pts.iter().map(|&(x, v)| [x, v_to_y(v)]).collect();
    if stroke_pts.len() >= 2 {
        let last_rel = pts.last().map(|p| p.1).unwrap_or(0.0);
        let col_l = if last_rel >= 0.0 { t.bull } else { t.bear };
        *sh = sh.clone().stroke(stroke_pts, 1.5, col_l);
        push_axis_pill(
            axis_labels,
            "cvd-pill",
            plot_w,
            plot_h,
            v_to_y(last_rel),
            col_l,
            format_compact(last_rel),
        );
    }
    let cur = hovered_idx
        .and_then(|i| rt.cvd.cvd.get(i).copied().flatten())
        .map(|v| format_compact(v - base))
        .unwrap_or_else(|| "—".into());
    format!("CVD (Cumulative Volume Delta)  Δ {cur}")
}
