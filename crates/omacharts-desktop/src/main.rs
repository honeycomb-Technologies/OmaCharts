mod chart_render;
mod icons;
mod oscillators_render;
mod state;
mod theme;
mod ui;

use rune::{AppSpec, KeyEvent, Tx, Waker};
use state::AppState;

fn setup(s: &mut AppState, waker: Waker) {
    s.setup_live(waker);
}

fn poll(s: &mut AppState, now: f64, tx: &mut Tx) -> bool {
    let dirty = s.poll(now);
    if dirty {
        tx.instant();
    }
    dirty
}

fn on_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    ui::handle_key(s, ev, tx)
}

fn main() {
    rune::set_app_id("omacharts");

    rune::run(AppSpec {
        min_size: Some((640.0, 420.0)),
        scenes: &[
            ("demo", state::seed_demo_scene),
            ("lavender", state::seed_lavender_ha_scene),
            ("light", state::seed_light_scene),
            ("dark", state::seed_dark_scene),
            ("theme", state::seed_theme_modal_scene),
            ("indicators", state::seed_indicators_scene),
            ("ind_modal", state::seed_indicators_modal_scene),
            ("drawing_edit", state::seed_drawing_edit_scene),
            ("sync", state::seed_sync_scene),
        ],
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new("OmaCharts", (1440.0, 900.0), AppState::new, ui::view)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use omacharts_core::db::{OmaDb, ThemePreset};
    use omacharts_core::drawings::{DrawingGeometry, DrawingTool, MagnetMode};
    use omacharts_core::types::CandleStyle;
    use rune::{Env, Key, KeyEvent, Mods, Runtime, WheelEvent};

    fn test_runtime() -> Runtime<AppState> {
        let mut s = AppState::new();
        // Isolate every test in an in-memory SQLite DB so user state is never touched
        s.db = OmaDb::open_in_memory().expect("in-memory sqlite");
        state::seed_demo_scene(&mut s);
        s.runtimes.get_mut("tile-1").unwrap().drawings.clear();
        let mut rt = Runtime::new(s, ui::view, (1440.0, 900.0), Env::new(true, 1.0));
        rt.on_key = Some(on_key);
        rt.frame(0.0);
        // Second frame picks up `on_layout` measured pane dimensions
        rt.frame(0.016);
        rt
    }

    fn main_pane_origin(rt: &Runtime<AppState>) -> [f32; 4] {
        rt.presented("main-pane-tile-1")
            .expect("main pane presented")
            .0
    }

    fn click_at(rt: &mut Runtime<AppState>, x: f32, y: f32) {
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
    }

    fn drag_between(rt: &mut Runtime<AppState>, x1: f32, y1: f32, x2: f32, y2: f32) {
        rt.pointer_move(x1, y1);
        rt.pointer_down(x1, y1);
        let steps = 5;
        for i in 1..=steps {
            let f = i as f32 / steps as f32;
            rt.pointer_move(x1 + (x2 - x1) * f, y1 + (y2 - y1) * f);
        }
        rt.pointer_up(x2, y2);
        rt.frame(0.016);
    }

    #[test]
    fn all_15_drawing_tools_work_and_persist_to_sqlite() {
        let mut rt = test_runtime();
        let [ox, oy, pw, ph] = main_pane_origin(&rt);
        assert!(pw > 600.0 && ph > 300.0);
        rt.state.magnet = MagnetMode::Off;

        let p = |fx: f32, fy: f32| (ox + pw * fx, oy + ph * fy);

        // 1. Trendline (press-drag-release)
        rt.state.active_tool = DrawingTool::Trendline;
        let (x1, y1) = p(0.15, 0.70);
        let (x2, y2) = p(0.45, 0.35);
        drag_between(&mut rt, x1, y1, x2, y2);
        assert!(matches!(
            rt.state.runtimes["tile-1"].drawings.last().unwrap().geometry,
            DrawingGeometry::Trendline { .. }
        ));
        assert_eq!(rt.state.active_tool, DrawingTool::Cursor);

        // 2. Ray (click-click)
        rt.state.active_tool = DrawingTool::Ray;
        let (x1, y1) = p(0.20, 0.65);
        let (x2, y2) = p(0.35, 0.50);
        click_at(&mut rt, x1, y1);
        assert_eq!(rt.state.draft_points.len(), 1);
        click_at(&mut rt, x2, y2);
        assert!(matches!(
            rt.state.runtimes["tile-1"].drawings.last().unwrap().geometry,
            DrawingGeometry::Ray { .. }
        ));

        // 3. Extended (click-click)
        rt.state.active_tool = DrawingTool::Extended;
        let (x1, y1) = p(0.25, 0.55);
        let (x2, y2) = p(0.50, 0.40);
        click_at(&mut rt, x1, y1);
        click_at(&mut rt, x2, y2);
        assert!(matches!(
            rt.state.runtimes["tile-1"].drawings.last().unwrap().geometry,
            DrawingGeometry::Extended { .. }
        ));

        // 4. HLine (1-click)
        rt.state.active_tool = DrawingTool::HLine;
        let (x1, y1) = p(0.40, 0.45);
        click_at(&mut rt, x1, y1);
        assert!(matches!(
            rt.state.runtimes["tile-1"].drawings.last().unwrap().geometry,
            DrawingGeometry::HLine { .. }
        ));

        // 5. HRay (1-click)
        rt.state.active_tool = DrawingTool::HRay;
        let (x1, y1) = p(0.30, 0.52);
        click_at(&mut rt, x1, y1);
        assert!(matches!(
            rt.state.runtimes["tile-1"].drawings.last().unwrap().geometry,
            DrawingGeometry::HRay { .. }
        ));

        // 6. VLine (1-click)
        rt.state.active_tool = DrawingTool::VLine;
        let (x1, y1) = p(0.38, 0.50);
        click_at(&mut rt, x1, y1);
        assert!(matches!(
            rt.state.runtimes["tile-1"].drawings.last().unwrap().geometry,
            DrawingGeometry::VLine { .. }
        ));

        // 7. Parallel Channel (3-click)
        rt.state.active_tool = DrawingTool::Channel;
        let (x1, y1) = p(0.20, 0.68);
        let (x2, y2) = p(0.55, 0.38);
        let (x3, y3) = p(0.38, 0.65);
        click_at(&mut rt, x1, y1);
        click_at(&mut rt, x2, y2);
        click_at(&mut rt, x3, y3);
        assert!(matches!(
            rt.state.runtimes["tile-1"].drawings.last().unwrap().geometry,
            DrawingGeometry::Channel { .. }
        ));

        // 8. Fibonacci Retracement (drag)
        rt.state.active_tool = DrawingTool::Fib;
        let (x1, y1) = p(0.22, 0.72);
        let (x2, y2) = p(0.52, 0.22);
        drag_between(&mut rt, x1, y1, x2, y2);
        assert!(matches!(
            rt.state.runtimes["tile-1"].drawings.last().unwrap().geometry,
            DrawingGeometry::Fib { ref levels, .. } if levels.iter().any(|l| (l.ratio - 0.618).abs() < 1e-4)
        ));

        // 9. Rectangle (drag)
        rt.state.active_tool = DrawingTool::Rect;
        let (x1, y1) = p(0.45, 0.60);
        let (x2, y2) = p(0.62, 0.45);
        drag_between(&mut rt, x1, y1, x2, y2);
        assert!(matches!(
            rt.state.runtimes["tile-1"].drawings.last().unwrap().geometry,
            DrawingGeometry::Rect { .. }
        ));

        // 10. Long R:R Position (drag UP to target -> target > entry > stop)
        rt.state.active_tool = DrawingTool::LongPos;
        let (x1, y1) = p(0.55, 0.58);
        let (x2, y2) = p(0.72, 0.34);
        drag_between(&mut rt, x1, y1, x2, y2);
        match &rt.state.runtimes["tile-1"].drawings.last().unwrap().geometry {
            DrawingGeometry::LongPos {
                entry,
                stop_price,
                target_price,
                ..
            } => {
                assert!(*target_price > entry.price && entry.price > *stop_price);
            }
            other => panic!("Expected LongPos, got {other:?}"),
        }

        // 11. Short R:R Position (drag DOWN to target -> stop > entry > target)
        rt.state.active_tool = DrawingTool::ShortPos;
        let (x1, y1) = p(0.58, 0.34);
        let (x2, y2) = p(0.74, 0.62);
        drag_between(&mut rt, x1, y1, x2, y2);
        match &rt.state.runtimes["tile-1"].drawings.last().unwrap().geometry {
            DrawingGeometry::ShortPos {
                entry,
                stop_price,
                target_price,
                ..
            } => {
                assert!(*stop_price > entry.price && entry.price > *target_price);
            }
            other => panic!("Expected ShortPos, got {other:?}"),
        }

        // 12. FRVP Fixed-Range Volume Profile (drag)
        rt.state.active_tool = DrawingTool::Frvp;
        let (x1, y1) = p(0.25, 0.50);
        let (x2, y2) = p(0.65, 0.50);
        drag_between(&mut rt, x1, y1, x2, y2);
        assert!(matches!(
            rt.state.runtimes["tile-1"].drawings.last().unwrap().geometry,
            DrawingGeometry::Frvp { .. }
        ));

        // 13. Measure tool (drag)
        rt.state.active_tool = DrawingTool::Measure;
        let (x1, y1) = p(0.30, 0.66);
        let (x2, y2) = p(0.48, 0.30);
        drag_between(&mut rt, x1, y1, x2, y2);
        assert!(matches!(
            rt.state.runtimes["tile-1"].drawings.last().unwrap().geometry,
            DrawingGeometry::Measure { .. }
        ));

        // 14. Brush freehand stroke (press -> multi-move -> up)
        rt.state.active_tool = DrawingTool::Brush;
        let (x1, y1) = p(0.32, 0.42);
        let (x2, y2) = p(0.44, 0.36);
        drag_between(&mut rt, x1, y1, x2, y2);
        match &rt.state.runtimes["tile-1"].drawings.last().unwrap().geometry {
            DrawingGeometry::Brush { points } => assert!(points.len() >= 5),
            other => panic!("Expected Brush, got {other:?}"),
        }

        // 15. Text Annotation (click opens modal -> click Place Text button commits)
        rt.state.active_tool = DrawingTool::Text;
        let (x1, y1) = p(0.42, 0.28);
        click_at(&mut rt, x1, y1);
        assert!(matches!(rt.state.modal, state::ActiveModal::TextNote { .. }));
        rt.state.text_note_input = rune::TextEdit::new("Breakout Zone");
        rt.frame(0.016);
        let [bx, by, bw, bh] = rt
            .presented("btn-place-text")
            .expect("Place Text button presented")
            .0;
        click_at(&mut rt, bx + bw * 0.5, by + bh * 0.5);
        assert_eq!(rt.state.modal, state::ActiveModal::None);
        match &rt.state.runtimes["tile-1"].drawings.last().unwrap().geometry {
            DrawingGeometry::Text { text, .. } => assert_eq!(text, "Breakout Zone"),
            other => panic!("Expected Text, got {other:?}"),
        }

        // Verify ALL 15 drawings exist in memory, persisted in SQLite, AND render cleanly together
        assert_eq!(rt.state.runtimes["tile-1"].drawings.len(), 15);
        let persisted = rt.state.db.load_drawings("strike:NIGHT-USD").expect("db");
        assert_eq!(persisted.len(), 15);
        rt.frame(0.032);
    }

    #[test]
    fn drawing_hit_test_drag_move_undo_redo_delete_and_magnet() {
        let mut rt = test_runtime();
        let [ox, oy, pw, ph] = main_pane_origin(&rt);

        // Place HLine with Magnet Off
        rt.state.magnet = MagnetMode::Off;
        rt.state.active_tool = DrawingTool::HLine;
        let y_init = oy + ph * 0.50;
        click_at(&mut rt, ox + pw * 0.40, y_init);
        let initial_price = match rt.state.runtimes["tile-1"].drawings[0].geometry {
            DrawingGeometry::HLine { price } => price,
            _ => panic!("expected HLine"),
        };

        // Grab and drag HLine upward in Cursor mode
        assert_eq!(rt.state.active_tool, DrawingTool::Cursor);
        drag_between(&mut rt, ox + pw * 0.40, y_init, ox + pw * 0.40, oy + ph * 0.30);
        let moved_price = match rt.state.runtimes["tile-1"].drawings[0].geometry {
            DrawingGeometry::HLine { price } => price,
            _ => panic!("expected HLine"),
        };
        assert!(moved_price > initial_price, "dragging up must raise HLine price");
        let db_price = match rt.state.db.load_drawings("strike:NIGHT-USD").unwrap()[0].geometry {
            DrawingGeometry::HLine { price } => price,
            _ => panic!("expected HLine"),
        };
        assert!((db_price - moved_price).abs() < 1e-9);

        // Delete selected drawing via Delete key
        rt.key(KeyEvent::from(Key::Delete));
        rt.frame(0.016);
        assert!(rt.state.runtimes["tile-1"].drawings.is_empty());

        // Undo via Ctrl+Z restores it, Redo via Ctrl+Y deletes again
        let ctrl_mod = Mods {
            cmd: true,
            ctrl: true,
            ..Mods::default()
        };
        rt.key(KeyEvent {
            key: Key::Text("z".into()),
            mods: ctrl_mod,
        });
        rt.frame(0.016);
        assert_eq!(rt.state.runtimes["tile-1"].drawings.len(), 1);

        rt.key(KeyEvent {
            key: Key::Text("y".into()),
            mods: ctrl_mod,
        });
        rt.frame(0.016);
        assert!(rt.state.runtimes["tile-1"].drawings.is_empty());

        // Strong OHLC Magnet snaps exact price to candle O/H/L/C
        rt.state.magnet = MagnetMode::Strong;
        rt.state.active_tool = DrawingTool::HLine;
        click_at(&mut rt, ox + pw * 0.45, oy + ph * 0.45);
        let snapped_price = match rt.state.runtimes["tile-1"].drawings[0].geometry {
            DrawingGeometry::HLine { price } => price,
            _ => panic!("expected HLine"),
        };
        let matches_ohlc = rt.state.runtimes["tile-1"].candles.iter().any(|c| {
            (c.open - snapped_price).abs() < 1e-9
                || (c.high - snapped_price).abs() < 1e-9
                || (c.low - snapped_price).abs() < 1e-9
                || (c.close - snapped_price).abs() < 1e-9
        });
        assert!(matches_ohlc, "Strong magnet must snap to exact OHLC level");
    }

    #[test]
    fn navigation_heikin_ashi_and_themes_all_work() {
        let mut rt = test_runtime();
        let [ox, oy, pw, ph] = main_pane_origin(&rt);

        // Pan horizontally (dragging left shifts right_offset forward toward newer/future bars)
        let ro_before = rt.state.runtimes["tile-1"].right_offset;
        drag_between(&mut rt, ox + pw * 0.50, oy + ph * 0.50, ox + pw * 0.30, oy + ph * 0.50);
        assert!(rt.state.runtimes["tile-1"].right_offset > ro_before);

        // Zoom in via wheel UP (dy < 0 increases bar_spacing)
        let bs_before = rt.state.runtimes["tile-1"].bar_spacing;
        rt.wheel_event(WheelEvent::new(0.0, -120.0).at(ox + pw * 0.50, oy + ph * 0.50));
        rt.frame(0.016);
        assert!(rt.state.runtimes["tile-1"].bar_spacing > bs_before);

        // Toggle Log scale (L), Heikin Ashi (H), Auto-fit (A)
        rt.key(KeyEvent::from(Key::Text("l".into())));
        rt.key(KeyEvent::from(Key::Text("h".into())));
        rt.key(KeyEvent::from(Key::Text("a".into())));
        rt.frame(0.016);
        assert!(rt.state.active_tile().log_scale);
        assert_eq!(rt.state.active_tile().candle_style, CandleStyle::HeikinAshi);

        // Cycle Hollow & Line styles cleanly
        for style in [CandleStyle::Hollow, CandleStyle::Line, CandleStyle::Candles] {
            rt.state.set_candle_style(style);
            rt.frame(0.016);
        }

        // Switch through all 4 theme presets + custom hex overrides
        for (preset, expect_light) in [
            (ThemePreset::ClassicLight, true),
            (ThemePreset::ClassicDark, false),
            (ThemePreset::LavenderPlum, false),
            (ThemePreset::Omarchy, false),
        ] {
            rt.state.set_theme_preset(preset);
            rt.frame(0.016);
            if preset != ThemePreset::Omarchy {
                assert_eq!(rt.state.theme.is_light, expect_light);
            }
        }
        rt.state.theme_accent_input = rune::TextEdit::new("#C084FC");
        rt.state.apply_custom_theme_hexes();
        rt.frame(0.016);
        assert_eq!(rt.state.theme.accent_hex, "#C084FC");
    }

    #[test]
    fn hover_on_off_chart_never_animates_or_moves_asset_title() {
        let mut rt = test_runtime();
        let [ox, oy, pw, ph] = main_pane_origin(&rt);

        let (title_rect_idle, title_alpha_idle) = rt
            .presented("hud-asset-title")
            .expect("asset title presented idle");
        assert!((title_alpha_idle - 1.0).abs() < 0.001);

        // Move pointer ONTO the chart — crosshair pills mount at full opacity with zero animations
        rt.pointer_move(ox + pw * 0.42, oy + ph * 0.48);
        let needs_anim_on = rt.frame(0.016);
        assert!(!needs_anim_on, "moving onto chart must not start animations");
        let (title_rect_on, title_alpha_on) = rt
            .presented("hud-asset-title")
            .expect("asset title presented hovered");
        assert!((title_rect_on[0] - title_rect_idle[0]).abs() < 0.01);
        assert!((title_rect_on[1] - title_rect_idle[1]).abs() < 0.01);
        assert!((title_alpha_on - 1.0).abs() < 0.001);

        let (_, px_alpha) = rt.presented("xhair-price").expect("xhair price pill");
        let (_, tm_alpha) = rt.presented("xhair-time").expect("xhair time pill");
        assert!((px_alpha - 1.0).abs() < 0.001);
        assert!((tm_alpha - 1.0).abs() < 0.001);

        // Sweep across candles — zero animations, title stays pinned
        rt.pointer_move(ox + pw * 0.68, oy + ph * 0.32);
        assert!(!rt.frame(0.016), "moving across candles must not animate");
        let (title_rect_sweep, _) = rt.presented("hud-asset-title").unwrap();
        assert!((title_rect_sweep[0] - title_rect_idle[0]).abs() < 0.01);
        assert!((title_rect_sweep[1] - title_rect_idle[1]).abs() < 0.01);

        // Move OFF chart — crosshair pills unmount immediately, title NEVER moves or fades
        rt.pointer_move(10.0, 10.0);
        let needs_anim_off = rt.frame(0.016);
        assert!(!needs_anim_off, "moving off chart must not start exit animations");
        assert!(rt.presented("xhair-price").is_none());
        assert!(rt.presented("xhair-time").is_none());
        let (title_rect_off, title_alpha_off) = rt.presented("hud-asset-title").unwrap();
        assert!((title_rect_off[0] - title_rect_idle[0]).abs() < 0.01);
        assert!((title_rect_off[1] - title_rect_idle[1]).abs() < 0.01);
        assert!((title_alpha_off - 1.0).abs() < 0.001);
    }

    #[test]
    fn tradingview_resize_axis_scaling_and_pane_splitter_work() {
        let mut rt = test_runtime();
        let bs_initial = rt.state.runtimes["tile-1"].bar_spacing;
        let ro_initial = rt.state.runtimes["tile-1"].right_offset;

        // 1. Resize window to half-screen Hyprland tile and back to 1080p:
        //    TradingView invariant — bar_spacing & right_offset stay 100% preserved (no squashing!)
        rt.set_viewport((820.0, 560.0), 1.0);
        rt.frame(0.016);
        rt.frame(0.016);
        assert!((rt.state.runtimes["tile-1"].bar_spacing - bs_initial).abs() < 1e-6);
        assert!((rt.state.runtimes["tile-1"].right_offset - ro_initial).abs() < 1e-6);
        let [_, _, small_w, _] = main_pane_origin(&rt);
        assert!(small_w < 700.0);

        rt.set_viewport((1600.0, 960.0), 1.0);
        rt.frame(0.016);
        rt.frame(0.016);
        assert!((rt.state.runtimes["tile-1"].bar_spacing - bs_initial).abs() < 1e-6);
        assert!((rt.state.runtimes["tile-1"].right_offset - ro_initial).abs() < 1e-6);

        // 2. Drag Right Price Axis down -> disables auto_scale & widens manual price range
        let [pax, pay, paw, pah] = rt
            .presented("price-axis-hit-tile-1")
            .expect("price axis hit zone")
            .0;
        drag_between(
            &mut rt,
            pax + paw * 0.5,
            pay + pah * 0.30,
            pax + paw * 0.5,
            pay + pah * 0.70,
        );
        assert!(!rt.state.runtimes["tile-1"].auto_scale);
        let (m_min1, m_max1) = rt.state.runtimes["tile-1"]
            .manual_price_range
            .expect("manual price range set");
        assert!(m_max1 > m_min1);

        // 3. While auto_scale is OFF, dragging main plot vertically pans price 1:1
        let [ox, oy, pw, ph] = main_pane_origin(&rt);
        drag_between(&mut rt, ox + pw * 0.45, oy + ph * 0.40, ox + pw * 0.45, oy + ph * 0.55);
        let (m_min2, _) = rt.state.runtimes["tile-1"].manual_price_range.unwrap();
        assert!(m_min2 > m_min1, "dragging down in manual mode must pan visible price window up");

        // 4. Click Bottom-Right `A` Auto-Scale micro-button -> restores auto_scale
        let [ax, ay, aw, ah] = rt.presented("axis-btn-auto").expect("A button").0;
        click_at(&mut rt, ax + aw * 0.5, ay + ah * 0.5);
        assert!(rt.state.runtimes["tile-1"].auto_scale);
        assert!(rt.state.runtimes["tile-1"].manual_price_range.is_none());

        // 5. Drag Bottom Time Axis left -> zooms IN (increases bar_spacing)
        let bs_before_taxis = rt.state.runtimes["tile-1"].bar_spacing;
        let [tax, tay, taw, tah] = rt
            .presented("time-axis-hit-tile-1")
            .expect("time axis hit zone")
            .0;
        drag_between(
            &mut rt,
            tax + taw * 0.60,
            tay + tah * 0.5,
            tax + taw * 0.30,
            tay + tah * 0.5,
        );
        assert!(
            rt.state.runtimes["tile-1"].bar_spacing > bs_before_taxis,
            "dragging time axis left must widen bar_spacing"
        );

        // 6. Drag VMC Pane Splitter up -> grows VMC pane fraction cleanly
        let frac_before = rt.state.runtimes["tile-1"].vmc_frac;
        let [sx, sy, sw, sh] = rt
            .presented("vmc-splitter-tile-1")
            .expect("vmc splitter")
            .0;
        drag_between(&mut rt, sx + sw * 0.5, sy + sh * 0.5, sx + sw * 0.5, sy - 90.0);
        assert!(
            rt.state.runtimes["tile-1"].vmc_frac > frac_before,
            "dragging VMC splitter up must grow VMC pane"
        );
    }

    #[test]
    fn all_overlays_oscillators_and_history_prepend_work() {
        let mut rt = test_runtime();

        // Open Indicators modal via real TopBar click, switch to Oscillators tab, and toggle RSI/MACD/Squeeze via UI!
        let [ibx, iby, ibw, ibh] = rt.presented("btn-ind-settings").expect("Indicators button").0;
        click_at(&mut rt, ibx + ibw * 0.5, iby + ibh * 0.5);
        assert_eq!(rt.state.modal, state::ActiveModal::IndicatorSettings);

        let [otx, oty, otw, oth] = rt.presented("ind-tab-Oscillators").expect("Oscillators tab").0;
        click_at(&mut rt, otx + otw * 0.5, oty + oth * 0.5);
        assert_eq!(rt.state.indicator_tab, state::IndicatorTab::Oscillators);

        for toggle_key in [
            "osc-toggle-rsi",
            "osc-toggle-macd",
            "osc-toggle-stochrsi",
            "osc-toggle-squeeze",
            "osc-toggle-atr",
            "osc-toggle-adx",
            "osc-toggle-cvd",
        ] {
            let [x, y, w, h] = rt.presented(toggle_key).expect(toggle_key).0;
            click_at(&mut rt, x + w * 0.5, y + h * 0.5);
        }

        // Also enable all price overlays via Overlays tab & close modal with Escape
        {
            let ind = &mut rt.state.workspace.indicators;
            ind.bollinger.enabled = true;
            ind.vwap.enabled = true;
            ind.supertrend.enabled = true;
            ind.ichimoku.enabled = true;
            ind.psar.enabled = true;
            ind.keltner.enabled = true;
            ind.vmc.show_price_divs = true;
            ind.show_index_line = true;
            rt.state.recompute_all_indicators();
        }
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.016);
        rt.frame(0.016);
        assert_eq!(rt.state.modal, state::ActiveModal::None);

        // Verify every single oscillator sub-pane mounted & presented cleanly
        for pane_key in [
            "vmc-pane-tile-1",
            "osc-rsi-tile-1",
            "osc-macd-tile-1",
            "osc-stochrsi-tile-1",
            "osc-squeeze-tile-1",
            "osc-atr-tile-1",
            "osc-adx-tile-1",
            "osc-cvd-tile-1",
        ] {
            assert!(
                rt.presented(pane_key).is_some(),
                "expected oscillator pane {pane_key} to be presented"
            );
        }

        // Verify prepending 500 older historical candles keeps right_offset & newest candle pixel X invariant!
        let last_candle_time = rt.state.runtimes["tile-1"].candles.last().unwrap().time;
        let oldest_time = rt.state.runtimes["tile-1"].candles.first().unwrap().time;
        let ro_before = rt.state.runtimes["tile-1"].right_offset;
        let older: Vec<omacharts_core::types::Candle> = (0..500)
            .map(|k| {
                let mut c = rt.state.runtimes["tile-1"].candles[0].clone();
                c.time = oldest_time - ((500 - k) as i64) * 180;
                c
            })
            .collect();
        let mut combined = older;
        combined.extend(rt.state.runtimes["tile-1"].candles.clone());
        rt.state.runtimes.get_mut("tile-1").unwrap().candles = combined;
        rt.state.recompute_all_indicators();
        rt.key(KeyEvent::from(Key::Text("l".into()))); // trigger frame rebuild
        rt.frame(0.016);

        assert_eq!(rt.state.runtimes["tile-1"].candles.len(), 860);
        assert_eq!(rt.state.runtimes["tile-1"].candles.last().unwrap().time, last_candle_time);
        assert!((rt.state.runtimes["tile-1"].right_offset - ro_before).abs() < 1e-9);
    }

    #[test]
    fn drawing_handles_future_drag_floating_toolbar_vrvp240_and_countdown_work() {
        let mut rt = test_runtime();
        let [ox, oy, pw, ph] = main_pane_origin(&rt);

        // 1. Verify Candle Countdown Timer is presented on the right price axis
        assert!(
            rt.presented("axis-candle-countdown").is_some(),
            "right-axis candle countdown timer must be presented"
        );

        // 2. Verify VRVP defaults to TradingView's 24 rows and is adjustable via HUD badge -> flat VRVP inspector!
        assert_eq!(rt.state.workspace.indicators.vrvp.row_count, 24);
        let [vx, vy, vw, vh] = rt.presented("hud-vrvp-badge").expect("VRVP HUD badge").0;
        click_at(&mut rt, vx + vw * 0.5, vy + vh * 0.5);
        assert_eq!(rt.state.modal, state::ActiveModal::IndicatorSettings);
        assert_eq!(rt.state.indicator_settings_id.as_deref(), Some("vrvp"));

        let [ix, iy, iw, ih] = rt.presented("vrvp-rows-inc").expect("+10 VRVP rows button").0;
        click_at(&mut rt, ix + iw * 0.5, iy + ih * 0.5);
        assert_eq!(rt.state.workspace.indicators.vrvp.row_count, 34);

        let [px, py, p_w, p_h] = rt.presented("vrvp-rows-120").expect("120 rows preset").0;
        click_at(&mut rt, px + p_w * 0.5, py + p_h * 0.5);
        assert_eq!(rt.state.workspace.indicators.vrvp.row_count, 120);

        let [p240x, p240y, p240w, p240h] = rt.presented("vrvp-rows-240").expect("240 rows preset").0;
        click_at(&mut rt, p240x + p240w * 0.5, p240y + p240h * 0.5);
        assert_eq!(rt.state.workspace.indicators.vrvp.row_count, 240);

        // Close modal via Escape
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.016);
        assert_eq!(rt.state.modal, state::ActiveModal::None);

        // 3. Open grouped Lines flyout from 52px vector left rail & select Trendline
        let [gx, gy, gw, gh] = rt
            .presented("rail-group-Lines")
            .expect("Lines group flyout caret")
            .0;
        click_at(&mut rt, gx + gw * 0.5, gy + gh * 0.5);
        assert!(rt.presented("tool-flyout").is_some());
        let [fx, fy, fw, fh] = rt
            .presented("fly-tool-Trendline")
            .expect("Trendline flyout item")
            .0;
        click_at(&mut rt, fx + fw * 0.5, fy + fh * 0.5);
        assert_eq!(rt.state.active_tool, DrawingTool::Trendline);
        assert!(rt.presented("tool-flyout").is_none());

        // 4. Drag a Trendline into FUTURE empty space past the last candle WITH Weak Magnet ON!
        rt.state.magnet = MagnetMode::Weak;
        let last_candle_time = rt.state.runtimes["tile-1"].candles.last().unwrap().time;
        let x1 = ox + pw * 0.45;
        let y1 = oy + ph * 0.65;
        let x2 = ox + pw * 0.89; // right inside empty future rightOffset space!
        let y2 = oy + ph * 0.38;
        drag_between(&mut rt, x1, y1, x2, y2);

        let (p1_init, p2_init) = match rt.state.runtimes["tile-1"].drawings[0].geometry {
            DrawingGeometry::Trendline { p1, p2, .. } => (p1, p2),
            _ => panic!("expected Trendline"),
        };
        assert!(
            p2_init.time > last_candle_time,
            "Trendline endpoint must drag freely into future space past last candle even with Magnet ON (p2={}, last={})",
            p2_init.time,
            last_candle_time
        );

        // 5. Floating Selected-Drawing Edit Toolbar must appear immediately!
        assert!(rt.presented("drawing-edit-bar").is_some());

        // 6. Grab ONLY the `p2` handle and drag it higher & even further into future space!
        //    Verify p1 stayed 100% locked while p2 moved and persisted to SQLite!
        let new_x2 = ox + pw * 0.91;
        let new_y2 = oy + ph * 0.24;
        drag_between(&mut rt, x2, y2, new_x2, new_y2);

        let (p1_after, p2_after) = match rt.state.runtimes["tile-1"].drawings[0].geometry {
            DrawingGeometry::Trendline { p1, p2, .. } => (p1, p2),
            _ => panic!("expected Trendline"),
        };
        assert_eq!(p1_after.time, p1_init.time, "dragging p2 handle must NOT move p1 time");
        assert!(
            (p1_after.price - p1_init.price).abs() < 1e-9,
            "dragging p2 handle must NOT move p1 price"
        );
        assert!(
            p2_after.price > p2_init.price,
            "dragging p2 handle upward must raise p2 price"
        );
        assert!(
            p2_after.time >= p2_init.time,
            "dragging p2 handle rightward must advance p2 time"
        );
        let db_tl = rt.state.db.load_drawings("strike:NIGHT-USD").unwrap();
        match db_tl[0].geometry {
            DrawingGeometry::Trendline { p2, .. } => {
                assert!((p2.price - p2_after.price).abs() < 1e-9);
            }
            _ => panic!("expected Trendline in SQLite"),
        }

        // 7. Test Condensed Floating Edit Toolbar + Popout HSV Color Wheel + Width/Style Popovers + Drawing Alarm!
        for btn_key in [
            "drw-pop-color",
            "drw-sw-2",
            "drw-color-done",
            "drw-pop-width",
            "drw-w-opt-3",
            "drw-pop-style",
            "drw-s-opt-Dashed",
            "drw-ext-r",
            "drw-btn-lock",
        ] {
            let [bx, by, bw, bh] = rt.presented(btn_key).expect(btn_key).0;
            click_at(&mut rt, bx + bw * 0.5, by + bh * 0.5);
        }
        {
            let d = &rt.state.runtimes["tile-1"].drawings[0];
            assert_eq!(d.color, "#FACC15");
            assert!((d.line_width - 3.0).abs() < 0.01);
            assert_eq!(d.line_style, omacharts_core::drawings::LineStyleKind::Dashed);
            assert!(d.locked);
            assert!(matches!(
                d.geometry,
                DrawingGeometry::Trendline { extend_right: true, .. }
            ));
        }

        // Open drawing alarm modal directly from the floating toolbar bell button & arm an alarm on the trendline!
        let [ax, ay, aw, ah] = rt.presented("drw-btn-alarm").expect("drawing alarm button").0;
        click_at(&mut rt, ax + aw * 0.5, ay + ah * 0.5);
        assert_eq!(rt.state.modal, crate::state::ActiveModal::AlertsModal);
        let [sx, sy, sw, sh] = rt.presented("btn-create-alert-submit").expect("create alarm submit").0;
        click_at(&mut rt, sx + sw * 0.5, sy + sh * 0.5);
        assert_eq!(rt.state.active_alert_count(), 1);
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.016);
        assert_eq!(rt.state.modal, crate::state::ActiveModal::None);

        // Clone creates a 2nd unlocked copy & selects it
        let [cx, cy, cw, ch] = rt.presented("drw-btn-clone").expect("clone button").0;
        click_at(&mut rt, cx + cw * 0.5, cy + ch * 0.5);
        assert_eq!(rt.state.runtimes["tile-1"].drawings.len(), 2);

        // Delete removes the cloned drawing cleanly
        let [dx, dy, dw, dh] = rt.presented("drw-btn-delete").expect("delete button").0;
        click_at(&mut rt, dx + dw * 0.5, dy + dh * 0.5);
        assert_eq!(rt.state.runtimes["tile-1"].drawings.len(), 1);
    }

    #[test]
    fn mark_candles_reject_last_trade_wicks_and_countdown_works_for_all_timeframes() {
        use crate::chart_render::candle_countdown_label_at;
        use omacharts_core::providers::strike::StrikeWsEvent;
        use omacharts_core::types::{Candle, ProviderId, StrikePriceType, parse_timeframe_seconds};

        let mut rt = test_runtime();
        rt.state.demo_mode = false;
        rt.state.workspace.tiles[0].strike_price_type = StrikePriceType::Mark;
        rt.state.workspace.tiles[0].timeframe = "7m".into(); // custom timeframe!

        let prev_count = rt.state.runtimes["tile-1"].candles.len();
        let prev_close = rt.state.runtimes["tile-1"].candles.last().unwrap().close;
        let prev_low = rt.state.runtimes["tile-1"].candles.last().unwrap().low;
        let future_ts = rt.state.runtimes["tile-1"].candles.last().unwrap().time + 420;

        // 1. A toxic Last-trade WS kline with a huge illiquid downward wick MUST NOT corrupt a MARK chart!
        rt.state.apply_strike_ws(StrikeWsEvent::KlineUpdate {
            symbol: "NIGHT-USD".into(),
            interval: "1m".into(),
            candle: Candle {
                time: future_ts,
                open: prev_close,
                high: prev_close * 1.15,
                low: prev_close * 0.45, // giant bogus last-trade liquidation wick!
                close: prev_close * 0.60,
                volume: 99_999.0,
                quote_volume: 5000.0,
                taker_buy_volume: 1000.0,
                trades: 1,
                global_volume: None,
            },
        });
        assert_eq!(
            rt.state.runtimes["tile-1"].candles.len(),
            prev_count,
            "Last-trade kline must NOT push a new bar onto a MARK chart"
        );
        assert!(
            (rt.state.runtimes["tile-1"].candles.last().unwrap().low - prev_low).abs() < 1e-12,
            "Last-trade wick must NOT poison MARK candle low"
        );

        // 2. A live MarkUpdate cleanly opens the current 7m UTC bucket with exact continuous Mark OHLC!
        let live_mark = prev_close * 1.003;
        rt.state.apply_strike_ws(StrikeWsEvent::MarkUpdate {
            symbol: "NIGHT-USD".into(),
            mark_price: live_mark,
            index_price: live_mark * 0.999,
            funding_rate: 0.0001,
        });
        let latest = rt.state.runtimes["tile-1"].candles.last().unwrap();
        assert_eq!(latest.open, prev_close);
        assert_eq!(latest.close, live_mark);
        assert!(latest.low >= prev_close.min(live_mark) - 1e-12);
        assert!(latest.high <= prev_close.max(live_mark) + 1e-12);

        // 3. Countdown timer works for EVERY native AND custom timeframe (even if last_bar_time is old)
        let now = 1_795_991_283_i64; // 2026-11-29 22:28:03 UTC
        let stale_bar = now - 36_000; // 10 hours ago!
        for tf in [
            "1m", "2m", "3m", "5m", "7m", "10m", "15m", "45m", "1h", "3h", "4h", "1d", "5d", "1w",
            "1M",
        ] {
            let step = parse_timeframe_seconds(tf).unwrap();
            let cd = candle_countdown_label_at(stale_bar, tf, step, ProviderId::Strike, now, false)
                .unwrap_or_else(|| panic!("countdown missing for timeframe {tf}"));
            assert!(
                cd.contains(':'),
                "countdown for {tf} should be formatted time, got {cd}"
            );
        }
        // Verify exact 7m countdown math at 22:28:03 UTC: 1795991283 % 420 = 303 -> 117s = 01:57
        assert_eq!(
            candle_countdown_label_at(stale_bar, "7m", 420, ProviderId::Strike, now, false)
                .as_deref(),
            Some("01:57")
        );

        // 4. Verify live UI renders the countdown timer on custom 7m timeframe AND inline HUD gear buttons edit indicators!
        rt.key(KeyEvent::from(Key::Text("a".into()))); // trigger frame rebuild
        rt.frame(0.016);
        assert!(
            rt.presented("axis-candle-countdown").is_some(),
            "custom 7m timeframe must render right-axis candle countdown pill"
        );
        let [gx, gy, gw, gh] = rt
            .presented("vmc-hud-cfg-tile-1")
            .expect("inline VMC HUD gear button")
            .0;
        click_at(&mut rt, gx + gw * 0.5, gy + gh * 0.5);
        assert_eq!(rt.state.modal, state::ActiveModal::IndicatorSettings);
        assert_eq!(rt.state.indicator_settings_id.as_deref(), Some("vmc"));
        let [incx, incy, incw, inch] = rt.presented("vmc-ch-inc").expect("VMC channel length +").0;
        click_at(&mut rt, incx + incw * 0.5, incy + inch * 0.5);
        assert_eq!(rt.state.workspace.indicators.vmc.wt_channel_len, 10);
    }
}
