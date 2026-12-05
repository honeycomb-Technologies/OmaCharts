use crate::chart_render::{chart_tile_view, qr_code_view};
use crate::icons::{
    asset_brand_el, brightness_bar_el, color_wheel_el, icon_bell, icon_chevron_v, icon_clone,
    icon_close_sm, icon_corner_caret, icon_eye, icon_gear, icon_line_style, icon_lock, icon_magnet,
    icon_omacharts_brand, icon_panel_right, icon_pause, icon_play, icon_plus, icon_redo,
    icon_search, icon_star, icon_stay_drawing, icon_trash, icon_undo, tool_icon,
};
use crate::state::{
    ActiveModal, AlertDraftTab, AlertIndicatorKind, AlertModalTab, AppState, ChartDragMode,
    DrawingPopover, IndicatorTab, ToolGroup, WatchlistTab, fit_tile_viewport,
};
use crate::theme::{OmaTheme, c, hex_color, hsv_to_hex, live_omarchy_swatches};
use omacharts_core::alerts::{
    AlertCrossingCondition, AlertFrequency, AlertSoundKind, AlertStatus, DrawingAlertSubTarget,
    VmcOscMetric, VmcSignalAlertKind, VrvpAlertLevel, default_sub_target_for_drawing,
    drawing_kind_slug, format_target_summary, is_alertable_drawing, resolve_drawing_target_price,
    sub_targets_for_drawing,
};
use omacharts_core::db::{LayoutMode, ThemePreset};
use omacharts_core::drawings::{Drawing, DrawingGeometry, DrawingTool, LineStyleKind, MagnetMode};
use omacharts_core::indicators::{
    EmaConfig, GridMode, IndicatorConfig, PriceSource, SmaConfig, VrvpDisplayMode, VrvpRowsLayout,
    VrvpVolumeSource,
};
use omacharts_core::types::{
    CandleStyle, MarketInfo, ProviderId, STANDARD_DAY_TIMEFRAMES, STANDARD_HOUR_TIMEFRAMES,
    STANDARD_MINUTE_TIMEFRAMES, StrikePriceType, format_interval_label, format_price,
    is_standard_timeframe, sort_timeframes_chronologically,
};
use rune::{
    Align, Color, Cursor, Cx, Drag, El, Key, KeyEvent, Phase, ScrollSpec, Spring, TextEdit,
    TextStyle, Tx, col, el, row, spacer, text, text_input,
};

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let t = &s.theme;

    let mut root = col()
        .key("omacharts-root")
        .instant_changes()
        .motion(Spring::NONE)
        .w_full()
        .h_full()
        .fill(t.bg)
        .child(top_bar(s, cx))
        .child(el().key("top-sep").w_full().h(1.0).fill(t.border))
        .child(
            row()
                .key("workspace-body")
                .w_full()
                .grow(1.0)
                .shrink()
                .min_h(0.0)
                .child(drawing_rail(s))
                .child(el().key("rail-sep").w(1.0).h_full().fill(t.border))
                .child(chart_grid(s, cx))
                .child(watchlist_panel(s, cx)),
        )
        .child(el().key("bot-sep").w_full().h(1.0).fill(t.border))
        .child(bottom_status_bar(s));

    // TradingView Condensed Floating Selected-Drawing Edit Toolbar + Popout Color Wheel / Width / Style
    if s.modal == ActiveModal::None
        && let Some(sel_drw) = s.selected_drawing()
    {
        let (bar_el, bar_x) = floating_drawing_toolbar(s, cx, sel_drw);
        root = root.child(bar_el);
        if s.drawing_popover != DrawingPopover::None {
            root = root.child(drawing_popover_card(s, sel_drw, bar_x));
        }
    }

    // Left-Rail Hover Tooltip (crisp 0ms pill right beside hovered icon)
    if s.modal == ActiveModal::None
        && s.open_tool_flyout.is_none()
        && let Some((ref label, ref shortcut, tip_y)) = s.hovered_rail_tip
    {
        let mut tip_row = row()
            .gap(8.0)
            .center_y()
            .child(text(label.clone()).font(TextStyle::new(11.0, 600.0)).color(t.text));
        if let Some(sc) = shortcut {
            tip_row = tip_row.child(
                text(sc.clone())
                    .font(TextStyle::new(9.5, 600.0).mono())
                    .color(t.text_dim),
            );
        }
        root = root.child(
            el()
                .key("rail-tooltip")
                .instant_changes()
                .motion(Spring::NONE)
                .absolute(58.0, tip_y.clamp(46.0, 820.0))
                .px(9.0)
                .py(5.0)
                .radius(5.0)
                .fill(t.elevated)
                .border(1.0, t.border_strong)
                .shadow(4.0, 12.0, Color::BLACK.alpha(0.35))
                .child(tip_row),
        );
    }

    // TradingView Grouped Left-Rail Flyout Sub-Menu with click-away scrim
    if s.modal == ActiveModal::None
        && let Some((group, fly_y)) = s.open_tool_flyout
    {
        root = root.child(
            el()
                .key("tool-flyout-scrim")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .on_background_press_tx(|st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.open_tool_flyout = None;
                })
                .child(tool_flyout_menu(s, group, fly_y).on_background_press(|_: &mut AppState| {})),
        );
    }

    // Popovers & Modals layered over the workspace
    match &s.modal {
        ActiveModal::None => {}
        ActiveModal::TimeframeMenu => root = root.child(timeframe_popover(s)),
        ActiveModal::CandleStyleMenu => root = root.child(candle_style_popover(s)),
        ActiveModal::SymbolSearch => root = root.child(symbol_search_modal(s)),
        ActiveModal::IndicatorSettings => root = root.child(indicator_settings_modal(s)),
        ActiveModal::AlertsModal => root = root.child(alerts_modal(s)),
        ActiveModal::ThemeSettings => root = root.child(theme_settings_modal(s)),
        ActiveModal::SyncModal => root = root.child(sync_modal(s)),
        ActiveModal::TextNote { tile_id, point } => {
            root = root.child(text_note_modal(s, tile_id.clone(), *point));
        }
        ActiveModal::EditTextNote {
            tile_id,
            drawing_id,
        } => {
            root = root.child(edit_text_note_modal(s, tile_id.clone(), drawing_id.clone()));
        }
    }

    if let Some((msg, _)) = &s.status_toast {
        root = root.child(
            el()
                .key("status-toast")
                .pin(None, None, Some(18.0), Some(18.0))
                .px(12.0)
                .py(7.0)
                .radius(t.corner_radius)
                .fill(t.elevated)
                .border(1.0, t.accent.alpha(0.65))
                .child(text(msg.clone()).font(TextStyle::new(11.5, 600.0)).color(t.text)),
        );
    }

    root
}

fn top_bar(s: &AppState, cx: &Cx<AppState>) -> El {
    let t = &s.theme;
    let active = s.active_tile();
    let market = s.market_for_key(&active.market_key);
    let r = t.corner_radius.min(6.0);
    let win_w = cx.layout_size("omacharts-root").map(|sz| sz[0]).unwrap_or(1440.0);
    let compact = win_w < 1180.0;
    let ultra_compact = win_w < 960.0;

    // Brand mark (authentic Omarchy Broken-O + Breakout Pulse) + live status dot
    let mut brand = row()
        .gap(if compact { 6.0 } else { 7.0 })
        .center_y()
        .px(4.0)
        .child(
            el()
                .size(24.0, 24.0)
                .radius(6.0)
                .continuous_corners()
                .fill(if t.is_light { c("#140D22") } else { t.bg })
                .border(1.0, t.accent.alpha(0.45))
                .center()
                .child(icon_omacharts_brand(
                    c("#C084FC"),
                    c("#2DD4BF"),
                    c("#F8FAFC"),
                    17.0,
                )),
        );
    if !ultra_compact {
        brand = brand.child(text("OmaCharts").font(TextStyle::new(12.5, 700.0)).color(t.text));
    }

    // Symbol trigger button (Ctrl+K) — clean borderless TradingView style with authentic brand icon
    let sym_btn = row()
        .key("btn-symbol")
        .h(28.0)
        .px(7.0)
        .gap(7.0)
        .center_y()
        .radius(r)
        .fill(Color::TRANSPARENT)
        .hover_fill(t.surface_alt)
        .cursor(Cursor::Pointer)
        .child(asset_brand_el(
            &market.base_asset,
            s.logo_image_for(&market.base_asset),
            hex_color(&market.badge_color, t.accent),
            18.0,
        ))
        .child(
            text(market.symbol.clone())
                .font(TextStyle::new(12.5, 700.0))
                .color(t.text),
        )
        .child(
            text(market.provider.as_str().to_uppercase())
                .font(TextStyle::new(9.0, 600.0).mono())
                .color(t.text_dim),
        )
        .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
            st.modal = ActiveModal::SymbolSearch;
            st.trigger_search();
            tx.focus("input-symbol-search", false);
        });

    // Starred quick-click timeframes (strictly chronological) + dropdown trigger
    let mut tf_strip = row().gap(2.0).center_y();
    let active_is_pinned = s.workspace.pinned_timeframes.contains(&active.timeframe);
    if !ultra_compact {
        for tf in &s.workspace.pinned_timeframes {
            let is_cur = active.timeframe == *tf;
            let tf_c = tf.clone();
            tf_strip = tf_strip.child(
                el()
                    .key(format!("tf-pill-{tf}"))
                    .h(26.0)
                    .px(if compact { 5.0 } else { 7.0 })
                    .center()
                    .radius(4.0)
                    .fill(if is_cur { t.accent_soft } else { Color::TRANSPARENT })
                    .hover_fill(t.surface_alt)
                    .cursor(Cursor::Pointer)
                    .child(
                        text(tf.clone())
                            .font(TextStyle::new(11.0, if is_cur { 700.0 } else { 500.0 }).mono())
                            .color(if is_cur { t.accent } else { t.text_muted }),
                    )
                    .on_press(move |st: &mut AppState| st.set_active_timeframe(tf_c.clone())),
            );
        }
    }
    let tf_menu_open = s.modal == ActiveModal::TimeframeMenu;
    let show_tf_label = ultra_compact || !active_is_pinned;
    let mut tf_trigger = row()
        .key("btn-tf-menu")
        .h(26.0)
        .px(if show_tf_label { 7.0 } else { 5.0 })
        .gap(4.0)
        .center_y()
        .radius(4.0)
        .fill(if tf_menu_open || !active_is_pinned {
            t.accent_soft
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(t.surface_alt)
        .cursor(Cursor::Pointer);
    if show_tf_label {
        tf_trigger = tf_trigger.child(
            text(active.timeframe.clone())
                .font(TextStyle::new(11.0, 700.0).mono())
                .color(if tf_menu_open || !active_is_pinned {
                    t.accent
                } else {
                    t.text
                }),
        );
    }
    tf_trigger = tf_trigger
        .child(icon_chevron_v(
            if tf_menu_open || !active_is_pinned {
                t.accent
            } else {
                t.text_muted
            },
            tf_menu_open,
        ))
        .on_press(|st: &mut AppState| {
            if st.modal == ActiveModal::TimeframeMenu {
                st.modal = ActiveModal::None;
                st.tf_add_open = false;
            } else {
                st.modal = ActiveModal::TimeframeMenu;
            }
        });
    tf_strip = tf_strip.child(tf_trigger);

    // Candle Style switcher (Candles / Heikin Ashi / Hollow / Line)
    let cs_open = s.modal == ActiveModal::CandleStyleMenu;
    let cs_label = match active.candle_style {
        CandleStyle::Candles => "Candles",
        CandleStyle::HeikinAshi => "HA",
        CandleStyle::Hollow => "Hollow",
        CandleStyle::Line => "Line",
    };
    let cs_active = cs_open || active.candle_style != CandleStyle::Candles;
    let candle_btn = row()
        .key("btn-candle-style")
        .h(28.0)
        .px(7.0)
        .gap(4.0)
        .center_y()
        .radius(4.0)
        .fill(if cs_active { t.accent_soft } else { Color::TRANSPARENT })
        .hover_fill(t.surface_alt)
        .cursor(Cursor::Pointer)
        .child(
            text(cs_label)
                .font(TextStyle::new(11.0, 600.0))
                .color(if cs_active { t.accent } else { t.text_muted }),
        )
        .child(icon_chevron_v(if cs_active { t.accent } else { t.text_dim }, cs_open))
        .on_press(|st: &mut AppState| {
            st.modal = if st.modal == ActiveModal::CandleStyleMenu {
                ActiveModal::None
            } else {
                ActiveModal::CandleStyleMenu
            };
        });

    // Strike price type switcher (Mark / Last / Index)
    let mut price_type_strip = row().gap(2.0).center_y();
    if market.provider == ProviderId::Strike {
        for (pt, lbl) in [
            (StrikePriceType::Mark, "MARK"),
            (StrikePriceType::Last, "LAST"),
            (StrikePriceType::Index, "IDX"),
        ] {
            let cur = active.strike_price_type == pt;
            price_type_strip = price_type_strip.child(
                el()
                    .key(format!("pt-{lbl}"))
                    .h(24.0)
                    .px(6.0)
                    .center()
                    .radius(4.0)
                    .fill(if cur { t.accent_soft } else { Color::TRANSPARENT })
                    .hover_fill(t.surface_alt)
                    .cursor(Cursor::Pointer)
                    .child(
                        text(lbl)
                            .font(TextStyle::new(9.5, if cur { 700.0 } else { 500.0 }).mono())
                            .color(if cur { t.accent } else { t.text_dim }),
                    )
                    .on_press(move |st: &mut AppState| st.set_strike_price_type(pt)),
            );
        }
    }

    // Indicator quick toggles (EMA, VRVP, VMC) + Indicators dialog
    let ema_on = s.workspace.indicators.emas.iter().any(|e| e.visible);
    let vrvp_on = s.workspace.indicators.vrvp.enabled;
    let vmc_on = s.workspace.indicators.vmc.enabled;

    let ind_strip = row()
        .gap(2.0)
        .center_y()
        .child(toggle_chip("EMA", ema_on, t, |st| {
            let any_on = st.workspace.indicators.emas.iter().any(|e| e.visible);
            for e in &mut st.workspace.indicators.emas {
                e.visible = !any_on;
            }
            st.recompute_all_indicators();
        }))
        .child(toggle_chip("VRVP", vrvp_on, t, |st| {
            st.workspace.indicators.vrvp.enabled = !st.workspace.indicators.vrvp.enabled;
            st.save_workspace();
        }))
        .child(toggle_chip("VMC", vmc_on, t, |st| {
            st.workspace.indicators.vmc.enabled = !st.workspace.indicators.vmc.enabled;
            st.recompute_all_indicators();
        }))
        .child(
            el()
                .key("btn-ind-settings")
                .h(26.0)
                .px(8.0)
                .center()
                .radius(4.0)
                .fill(if s.modal == ActiveModal::IndicatorSettings {
                    t.accent_soft
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(
                    text(if compact { "fx Ind" } else { "fx Indicators" })
                        .font(TextStyle::new(11.0, 600.0))
                        .color(if s.modal == ActiveModal::IndicatorSettings {
                            t.accent
                        } else {
                            t.text
                        }),
                )
                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    if st.modal == ActiveModal::IndicatorSettings {
                        st.modal = ActiveModal::None;
                    } else {
                        st.open_indicators_modal(None);
                        tx.focus("input-indicator-search", false);
                    }
                }),
        );

    // Split screen controls (cycle button when ultra_compact so right controls never scroll off)
    let mut split_strip = row().gap(2.0).center_y();
    if ultra_compact {
        let (next_mode, cur_lbl) = match s.workspace.layout {
            LayoutMode::Single => (LayoutMode::SplitH, "1×1"),
            LayoutMode::SplitH => (LayoutMode::SplitV, "1×2"),
            LayoutMode::SplitV => (LayoutMode::Quad, "2×1"),
            LayoutMode::Quad => (LayoutMode::Single, "2×2"),
        };
        split_strip = split_strip.child(
            el()
                .key("layout-cycle")
                .h(24.0)
                .px(6.0)
                .center()
                .radius(4.0)
                .fill(t.accent_soft)
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(text(cur_lbl).font(TextStyle::new(10.0, 600.0).mono()).color(t.accent))
                .on_press(move |st: &mut AppState| st.set_layout(next_mode)),
        );
    } else {
        for (mode, lbl) in [
            (LayoutMode::Single, "1×1"),
            (LayoutMode::SplitH, "1×2"),
            (LayoutMode::SplitV, "2×1"),
            (LayoutMode::Quad, "2×2"),
        ] {
            let cur = s.workspace.layout == mode;
            split_strip = split_strip.child(
                el()
                    .key(format!("layout-{lbl}"))
                    .h(24.0)
                    .px(if compact { 4.5 } else { 6.0 })
                    .center()
                    .radius(4.0)
                    .fill(if cur { t.accent_soft } else { Color::TRANSPARENT })
                    .hover_fill(t.surface_alt)
                    .cursor(Cursor::Pointer)
                    .child(
                        text(lbl)
                            .font(TextStyle::new(10.0, 600.0).mono())
                            .color(if cur { t.accent } else { t.text_muted }),
                    )
                    .on_press(move |st: &mut AppState| st.set_layout(mode)),
            );
        }
    }

    // LOG / FIT / Theme / Sync / Watchlist Toggle — clean borderless TradingView toolbar controls
    let right_controls = row()
        .gap(2.0)
        .center_y()
        .child(toggle_chip("LOG", active.log_scale, t, |st| {
            st.active_tile_mut().log_scale = !st.active_tile().log_scale;
            st.save_workspace();
        }))
        .child(
            el()
                .key("btn-fit")
                .h(26.0)
                .px(7.0)
                .center()
                .radius(4.0)
                .fill(Color::TRANSPARENT)
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(text("FIT").font(TextStyle::new(10.0, 600.0).mono()).color(t.text_muted))
                .on_press(|st: &mut AppState| {
                    let tid = st.workspace.active_tile_id.clone();
                    if let Some(rt) = st.runtimes.get_mut(&tid) {
                        fit_tile_viewport(rt);
                    }
                }),
        )
        .child({
            let armed_cnt = s.active_alert_count();
            let unread = s.unread_alert_count;
            let open = s.modal == ActiveModal::AlertsModal;
            let warn_ink = if t.is_light { c("#B45309") } else { c("#F59E0B") };
            let bell_col = if unread > 0 {
                warn_ink
            } else if open || armed_cnt > 0 {
                t.accent
            } else {
                t.text_muted
            };
            let mut inner = row()
                .gap(4.0)
                .center_y()
                .child(icon_bell(bell_col, armed_cnt > 0 || unread > 0));
            if unread > 0 {
                inner = inner.child(
                    text(unread.to_string())
                        .font(TextStyle::new(9.5, 700.0).mono())
                        .color(warn_ink),
                );
            } else if armed_cnt > 0 {
                inner = inner.child(
                    text(armed_cnt.to_string())
                        .font(TextStyle::new(9.5, 600.0).mono())
                        .color(t.accent),
                );
            } else if !compact {
                inner = inner.child(
                    text("Alarms")
                        .font(TextStyle::new(10.5, 500.0))
                        .color(t.text_muted),
                );
            }
            el()
                .key("btn-alerts")
                .h(28.0)
                .px(7.0)
                .center()
                .radius(4.0)
                .fill(if open {
                    t.accent_soft
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(inner)
                .on_press(|st: &mut AppState| {
                    if st.modal == ActiveModal::AlertsModal {
                        st.modal = ActiveModal::None;
                    } else {
                        let tab = if st.unread_alert_count > 0 {
                            AlertModalTab::Log
                        } else if st.active_alert_count() > 0 {
                            AlertModalTab::Active
                        } else {
                            AlertModalTab::Create
                        };
                        st.open_alerts_modal(tab);
                    }
                })
        })
        .child(
            el()
                .key("btn-theme")
                .h(28.0)
                .px(7.0)
                .center()
                .radius(4.0)
                .fill(if s.modal == ActiveModal::ThemeSettings {
                    t.accent_soft
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(
                    row()
                        .gap(5.0)
                        .center_y()
                        .child(el().size(7.0, 7.0).radius(3.5).fill(t.accent))
                        .child(text("Theme").font(TextStyle::new(10.5, 500.0)).color(t.text_muted)),
                )
                .on_press(|st: &mut AppState| {
                    st.modal = if st.modal == ActiveModal::ThemeSettings {
                        ActiveModal::None
                    } else {
                        ActiveModal::ThemeSettings
                    };
                }),
        )
        .child(
            el()
                .key("btn-sync")
                .h(28.0)
                .px(7.0)
                .center()
                .radius(4.0)
                .fill(if s.modal == ActiveModal::SyncModal {
                    t.accent_soft
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(
                    text("Sync")
                        .font(TextStyle::new(10.5, if s.modal == ActiveModal::SyncModal { 600.0 } else { 500.0 }))
                        .color(if s.modal == ActiveModal::SyncModal { t.accent } else { t.text_muted }),
                )
                .on_press(|st: &mut AppState| {
                    st.modal = if st.modal == ActiveModal::SyncModal {
                        ActiveModal::None
                    } else {
                        ActiveModal::SyncModal
                    };
                }),
        )
        .child(
            el()
                .key("btn-wl-toggle")
                .h(28.0)
                .w(28.0)
                .center()
                .radius(4.0)
                .fill(if s.workspace.show_watchlist { t.accent_soft } else { Color::TRANSPARENT })
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(icon_panel_right(
                    if s.workspace.show_watchlist { t.accent } else { t.text_muted },
                    s.workspace.show_watchlist,
                ))
                .on_press(|st: &mut AppState| {
                    st.workspace.show_watchlist = !st.workspace.show_watchlist;
                    st.save_workspace();
                }),
        );

    let sep = || el().w(1.0).h(18.0).fill(t.border);

    let bar = row()
        .key("top-bar-inner")
        .w_full()
        .h(42.0)
        .px(if compact { 6.0 } else { 8.0 })
        .gap(if compact { 5.0 } else { 8.0 })
        .center_y()
        .fill(t.surface)
        .child(brand)
        .child(sep())
        .child(sym_btn)
        .child(sep())
        .child(tf_strip)
        .child(candle_btn)
        .child(price_type_strip)
        .child(sep())
        .child(ind_strip)
        .child(spacer())
        .child(split_strip)
        .child(sep())
        .child(right_controls);

    el().key("top-bar")
        .w_full()
        .h(42.0)
        .fill(t.surface)
        .scroll_x()
        .child(bar)
}

fn toggle_chip(
    label: &'static str,
    active: bool,
    t: &OmaTheme,
    on_click: impl Fn(&mut AppState) + 'static,
) -> El {
    el()
        .key(format!("chip-{label}"))
        .h(26.0)
        .px(7.0)
        .center()
        .radius(4.0)
        .fill(if active { t.accent_soft } else { Color::TRANSPARENT })
        .hover_fill(t.surface_alt)
        .cursor(Cursor::Pointer)
        .child(
            text(label)
                .font(TextStyle::new(10.5, if active { 600.0 } else { 500.0 }).mono())
                .color(if active { t.accent } else { t.text_muted }),
        )
        .on_press(on_click)
}

fn drawing_rail(s: &AppState) -> El {
    let t = &s.theme;
    let tip_hover = |el_in: El, label: &'static str, shortcut: Option<&'static str>, tip_y: f32| {
        let lbl = label.to_string();
        let sc = shortcut.map(str::to_string);
        el_in.on_hover_change(move |st: &mut AppState, inside: bool, tx: &mut Tx| {
            tx.instant();
            if inside {
                st.hovered_rail_tip = Some((lbl.clone(), sc.clone(), tip_y));
            } else if st
                .hovered_rail_tip
                .as_ref()
                .map(|x| x.0 == lbl)
                .unwrap_or(false)
            {
                st.hovered_rail_tip = None;
            }
        })
    };

    let standalone_tool = |tool: DrawingTool, tip_y: f32| {
        let cur = s.active_tool == tool;
        let icon_col = if cur { t.accent } else { t.text_muted };
        let icon_bg = if cur { t.surface_alt } else { t.surface };
        tip_hover(
            el()
                .key(format!("tool-{tool:?}"))
                .instant_changes()
                .motion(Spring::NONE)
                .size(38.0, 34.0)
                .center()
                .radius(5.0)
                .fill(if cur { t.accent_soft } else { Color::TRANSPARENT })
                .hover_fill(t.surface_alt)
                .border(0.5, if cur { t.accent.alpha(0.75) } else { Color::TRANSPARENT })
                .cursor(Cursor::Pointer)
                .child(tool_icon(tool, icon_col, icon_bg))
                .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.select_tool(tool);
                }),
            tool.label(),
            tool.shortcut(),
            tip_y,
        )
    };

    let grouped_tool = |group: ToolGroup, rep: DrawingTool, tip_y: f32| {
        let in_group = group.tools().contains(&s.active_tool);
        let fly_open = matches!(s.open_tool_flyout, Some((g, _)) if g == group);
        let icon_col = if in_group || fly_open { t.accent } else { t.text_muted };
        let icon_bg = if in_group || fly_open { t.surface_alt } else { t.surface };

        let main_btn = tip_hover(
            el()
                .key(format!("tool-{rep:?}"))
                .instant_changes()
                .motion(Spring::NONE)
                .size(34.0, 34.0)
                .center()
                .radius(5.0)
                .fill(if in_group { t.accent_soft } else { Color::TRANSPARENT })
                .hover_fill(t.surface_alt)
                .border(0.5, if in_group { t.accent.alpha(0.75) } else { Color::TRANSPARENT })
                .cursor(Cursor::Pointer)
                .child(tool_icon(rep, icon_col, icon_bg))
                .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    if st.active_tool == rep {
                        st.open_tool_flyout = if matches!(st.open_tool_flyout, Some((g, _)) if g == group) {
                            None
                        } else {
                            Some((group, tip_y))
                        };
                    } else {
                        st.select_tool(rep);
                    }
                })
                .on_secondary_press_local(move |st: &mut AppState, _, tx: &mut Tx| {
                    tx.instant();
                    st.open_tool_flyout = Some((group, tip_y));
                }),
            rep.label(),
            rep.shortcut(),
            tip_y,
        );

        let caret_btn = el()
            .key(format!("rail-group-{group:?}"))
            .instant_changes()
            .motion(Spring::NONE)
            .size(11.0, 34.0)
            .center()
            .radius(3.0)
            .fill(if fly_open { t.accent_soft } else { Color::TRANSPARENT })
            .hover_fill(t.surface_alt)
            .cursor(Cursor::Pointer)
            .child(icon_corner_caret(if fly_open || in_group { t.accent } else { t.text_dim }))
            .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                tx.instant();
                st.hovered_rail_tip = None;
                st.open_tool_flyout = if matches!(st.open_tool_flyout, Some((g, _)) if g == group) {
                    None
                } else {
                    Some((group, tip_y))
                };
            });

        row()
            .key(format!("rail-row-{group:?}"))
            .w(46.0)
            .h(34.0)
            .gap(1.0)
            .center_y()
            .child(main_btn)
            .child(caret_btn)
    };

    let mag_on = s.magnet != MagnetMode::Off;
    let mag_strong = s.magnet == MagnetMode::Strong;
    let mag_tip = match s.magnet {
        MagnetMode::Off => "Magnet: Off",
        MagnetMode::Weak => "Weak Magnet (OHLC)",
        MagnetMode::Strong => "Strong Magnet (OHLC)",
    };

    let stay_on = s.stay_in_drawing_mode;
    let lock_all = s.lock_all_drawings;
    let hide_all = s.hide_all_drawings;

    col()
        .key("drawing-rail")
        .instant_changes()
        .motion(Spring::NONE)
        .w(52.0)
        .h_full()
        .py(6.0)
        .gap(3.0)
        .center_y()
        .fill(t.surface)
        .scroll(ScrollSpec::default())
        .child(standalone_tool(DrawingTool::Cursor, 48.0))
        .child(grouped_tool(ToolGroup::Lines, s.group_line_tool, 85.0))
        .child(standalone_tool(DrawingTool::Fib, 122.0))
        .child(grouped_tool(ToolGroup::Shapes, s.group_shape_tool, 159.0))
        .child(standalone_tool(DrawingTool::Text, 196.0))
        .child(grouped_tool(ToolGroup::Positions, s.group_pos_tool, 233.0))
        .child(standalone_tool(DrawingTool::Measure, 270.0))
        .child(el().w(30.0).h(1.0).my(4.0).fill(t.border))
        .child(tip_hover(
            el()
                .key("tool-magnet")
                .instant_changes()
                .motion(Spring::NONE)
                .size(38.0, 34.0)
                .center()
                .radius(5.0)
                .fill(if mag_on { t.accent_soft } else { Color::TRANSPARENT })
                .hover_fill(t.surface_alt)
                .border(0.5, if mag_strong { t.accent } else { Color::TRANSPARENT })
                .cursor(Cursor::Pointer)
                .child(icon_magnet(if mag_on { t.accent } else { t.text_muted }, mag_strong))
                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.magnet = match st.magnet {
                        MagnetMode::Off => MagnetMode::Weak,
                        MagnetMode::Weak => MagnetMode::Strong,
                        MagnetMode::Strong => MagnetMode::Off,
                    };
                }),
            mag_tip,
            Some("M"),
            320.0,
        ))
        .child(tip_hover(
            el()
                .key("tool-stay-drawing")
                .instant_changes()
                .motion(Spring::NONE)
                .size(38.0, 34.0)
                .center()
                .radius(5.0)
                .fill(if stay_on { t.accent_soft } else { Color::TRANSPARENT })
                .hover_fill(t.surface_alt)
                .border(0.5, if stay_on { t.accent.alpha(0.75) } else { Color::TRANSPARENT })
                .cursor(Cursor::Pointer)
                .child(icon_stay_drawing(if stay_on { t.accent } else { t.text_muted }))
                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.stay_in_drawing_mode = !st.stay_in_drawing_mode;
                }),
            "Stay in Drawing Mode",
            None,
            357.0,
        ))
        .child(tip_hover(
            el()
                .key("tool-lock-all")
                .instant_changes()
                .motion(Spring::NONE)
                .size(38.0, 34.0)
                .center()
                .radius(5.0)
                .fill(if lock_all { t.accent_soft } else { Color::TRANSPARENT })
                .hover_fill(t.surface_alt)
                .border(0.5, if lock_all { t.accent.alpha(0.75) } else { Color::TRANSPARENT })
                .cursor(Cursor::Pointer)
                .child(icon_lock(if lock_all { t.accent } else { t.text_muted }, lock_all))
                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.lock_all_drawings = !st.lock_all_drawings;
                }),
            if lock_all { "Unlock All Drawings" } else { "Lock All Drawings" },
            None,
            394.0,
        ))
        .child(tip_hover(
            el()
                .key("tool-hide-all")
                .instant_changes()
                .motion(Spring::NONE)
                .size(38.0, 34.0)
                .center()
                .radius(5.0)
                .fill(if hide_all { t.accent_soft } else { Color::TRANSPARENT })
                .hover_fill(t.surface_alt)
                .border(0.5, if hide_all { t.accent.alpha(0.75) } else { Color::TRANSPARENT })
                .cursor(Cursor::Pointer)
                .child(icon_eye(if hide_all { t.accent } else { t.text_muted }, hide_all))
                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.hide_all_drawings = !st.hide_all_drawings;
                }),
            if hide_all { "Show All Drawings" } else { "Hide All Drawings" },
            None,
            431.0,
        ))
        .child(el().w(30.0).h(1.0).my(4.0).fill(t.border))
        .child({
            let can_undo = s
                .runtimes
                .get(&s.workspace.active_tile_id)
                .map(|r| !r.undo_stack.is_empty())
                .unwrap_or(false);
            tip_hover(
                el()
                    .key("tool-undo")
                    .instant_changes()
                    .motion(Spring::NONE)
                    .size(38.0, 34.0)
                    .center()
                    .radius(5.0)
                    .hover_fill(if can_undo { t.surface_alt } else { Color::TRANSPARENT })
                    .cursor(if can_undo { Cursor::Pointer } else { Cursor::Default })
                    .child(icon_undo(if can_undo {
                        t.text_muted
                    } else {
                        t.text_dim.alpha(0.42)
                    }))
                    .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                        tx.instant();
                        st.undo_drawing();
                    }),
                "Undo Drawing",
                Some("Ctrl+Z"),
                476.0,
            )
        })
        .child({
            let can_redo = s
                .runtimes
                .get(&s.workspace.active_tile_id)
                .map(|r| !r.redo_stack.is_empty())
                .unwrap_or(false);
            tip_hover(
                el()
                    .key("tool-redo")
                    .instant_changes()
                    .motion(Spring::NONE)
                    .size(38.0, 34.0)
                    .center()
                    .radius(5.0)
                    .hover_fill(if can_redo { t.surface_alt } else { Color::TRANSPARENT })
                    .cursor(if can_redo { Cursor::Pointer } else { Cursor::Default })
                    .child(icon_redo(if can_redo {
                        t.text_muted
                    } else {
                        t.text_dim.alpha(0.42)
                    }))
                    .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                        tx.instant();
                        st.redo_drawing();
                    }),
                "Redo Drawing",
                Some("Ctrl+Y"),
                513.0,
            )
        })
        .child(tip_hover(
            el()
                .key("tool-clear")
                .instant_changes()
                .motion(Spring::NONE)
                .size(38.0, 34.0)
                .center()
                .radius(5.0)
                .hover_fill(t.bear.alpha(0.16))
                .cursor(Cursor::Pointer)
                .child(icon_trash(t.text_muted))
                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.clear_active_drawings();
                }),
            "Remove All Drawings",
            None,
            550.0,
        ))
}

/// TradingView-style flyout sub-menu listing every tool in a left-rail group with 20px icon, full name & shortcut.
fn tool_flyout_menu(s: &AppState, group: ToolGroup, fly_y: f32) -> El {
    let t = &s.theme;
    let mut items = col()
        .key("tool-flyout")
        .instant_changes()
        .motion(Spring::NONE)
        .absolute(56.0, fly_y.clamp(46.0, 560.0))
        .w(232.0)
        .py(6.0)
        .radius(8.0)
        .continuous_corners()
        .fill(t.surface)
        .border(1.0, t.border_strong)
        .shadow(8.0, 24.0, Color::BLACK.alpha(0.42))
        .child(
            el()
                .w_full()
                .px(12.0)
                .pb(5.0)
                .child(
                    text(group.title().to_ascii_uppercase())
                        .font(TextStyle::new(9.5, 700.0))
                        .color(t.text_dim),
                ),
        )
        .child(el().w_full().h(1.0).mb(3.0).fill(t.border));

    for &tool in group.tools() {
        let active = s.active_tool == tool;
        let col_i = if active { t.accent } else { t.text_muted };
        let bg_i = if active { t.surface_alt } else { t.surface };
        let mut r = row()
            .key(format!("fly-tool-{tool:?}"))
            .instant_changes()
            .motion(Spring::NONE)
            .w_full()
            .h(32.0)
            .px(10.0)
            .gap(10.0)
            .center_y()
            .fill(if active { t.accent_soft } else { Color::TRANSPARENT })
            .hover_fill(t.surface_alt)
            .cursor(Cursor::Pointer)
            .child(tool_icon(tool, col_i, bg_i))
            .child(
                text(tool.label())
                    .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                    .color(if active { t.accent } else { t.text })
                    .grow(1.0),
            );
        if let Some(sc) = tool.shortcut() {
            r = r.child(
                text(sc)
                    .font(TextStyle::new(9.5, 600.0).mono())
                    .color(t.text_dim),
            );
        }
        items = items.child(r.on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
            tx.instant();
            st.select_tool(tool);
        }));
    }
    items
}

/// TradingView-style Condensed Floating Selected-Drawing Edit Toolbar:
/// `[● Color Wheel] | [2px ▾] | [— ▾] | [🔔 Set Alarm] | [Contextual] | [Clone] [Lock] [Delete]`.
fn floating_drawing_toolbar(s: &AppState, cx: &Cx<AppState>, drw: &Drawing) -> (El, f32) {
    let t = &s.theme;
    let win_w = cx.layout_size("omacharts-root").map(|sz| sz[0]).unwrap_or(1440.0);
    let wl_w = if s.workspace.show_watchlist { s.watchlist_width } else { 24.0 };
    let chart_w = (win_w - 53.0 - wl_w).max(320.0);
    let bar_est_w = 290.0_f32;
    let right_limit = (win_w - wl_w - bar_est_w - 18.0).max(62.0);
    let bar_x = if chart_w >= 820.0 {
        (53.0 + (chart_w - bar_est_w) * 0.56).clamp(390.0, right_limit.max(390.0))
    } else {
        (53.0 + (chart_w - bar_est_w) * 0.5).clamp(62.0, right_limit)
    };

    let sep = || el().w(1.0).h(18.0).mx(1.5).fill(t.border);
    let color_open = s.drawing_popover == DrawingPopover::ColorWheel;
    let width_open = s.drawing_popover == DrawingPopover::Width;
    let style_open = s.drawing_popover == DrawingPopover::Style;

    let style_lbl = match drw.line_style {
        LineStyleKind::Solid => "—",
        LineStyleKind::Dashed => "- -",
        LineStyleKind::Dotted => "···",
    };

    let mut bar = row()
        .key("drawing-edit-bar")
        .instant_changes()
        .motion(Spring::NONE)
        .absolute(bar_x, 50.0)
        .h(36.0)
        .px(7.0)
        .gap(3.0)
        .center_y()
        .radius(8.0)
        .continuous_corners()
        .fill(t.surface)
        .border(1.0, t.border_strong)
        .shadow(6.0, 18.0, Color::BLACK.alpha(0.38))
        // Compact Color Wheel Trigger [●]
        .child(
            el()
                .key("drw-pop-color")
                .size(26.0, 26.0)
                .center()
                .radius(5.0)
                .fill(if color_open { t.accent_soft } else { Color::TRANSPARENT })
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(
                    el()
                        .size(16.0, 16.0)
                        .radius(8.0)
                        .fill(hex_color(&drw.color, t.accent))
                        .border(1.5, if color_open { t.text } else { t.border_strong }),
                )
                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    if st.drawing_popover == DrawingPopover::ColorWheel {
                        st.drawing_popover = DrawingPopover::None;
                    } else {
                        st.sync_color_wheel_from_selected();
                        st.drawing_popover = DrawingPopover::ColorWheel;
                    }
                }),
        )
        // Compact Stroke Width Trigger [2px ▾]
        .child(
            el()
                .key("drw-pop-width")
                .h(24.0)
                .px(6.0)
                .center()
                .radius(4.0)
                .fill(if width_open { t.accent_soft } else { Color::TRANSPARENT })
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(
                    text(format!("{}px", drw.line_width.round() as u32))
                        .font(TextStyle::new(10.0, 600.0).mono())
                        .color(if width_open { t.accent } else { t.text }),
                )
                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.drawing_popover = if st.drawing_popover == DrawingPopover::Width {
                        DrawingPopover::None
                    } else {
                        DrawingPopover::Width
                    };
                }),
        )
        // Compact Line Style Trigger [— ▾]
        .child(
            el()
                .key("drw-pop-style")
                .h(24.0)
                .px(6.0)
                .center()
                .radius(4.0)
                .fill(if style_open { t.accent_soft } else { Color::TRANSPARENT })
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(
                    text(style_lbl)
                        .font(TextStyle::new(10.0, 700.0).mono())
                        .color(if style_open { t.accent } else { t.text }),
                )
                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.drawing_popover = if st.drawing_popover == DrawingPopover::Style {
                        DrawingPopover::None
                    } else {
                        DrawingPopover::Style
                    };
                }),
        );

    // TradingView-style Set Alarm directly on selected line / drawing!
    if is_alertable_drawing(drw) {
        let did = drw.id.clone();
        let armed = s.active_alerts_for_drawing(&did);
        let bell_col = if armed > 0 { c("#F59E0B") } else { t.text_muted };
        let mut bell_inner = row().gap(3.0).center_y().child(icon_bell(bell_col, armed > 0));
        if armed > 0 {
            bell_inner = bell_inner.child(
                text(armed.to_string())
                    .font(TextStyle::new(9.5, 700.0).mono())
                    .color(c("#F59E0B")),
            );
        }
        bar = bar.child(sep()).child(
            el()
                .key("drw-btn-alarm")
                .h(24.0)
                .px(6.0)
                .center()
                .radius(4.0)
                .fill(if armed > 0 {
                    c("#F59E0B").alpha(0.14)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(bell_inner)
                .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.open_drawing_alarm(&did);
                }),
        );
    }

    // Geometry-specific contextual controls
    match &drw.geometry {
        DrawingGeometry::Trendline {
            extend_left,
            extend_right,
            ..
        } => {
            let el_on = *extend_left;
            let er_on = *extend_right;
            bar = bar
                .child(sep())
                .child(
                    el()
                        .key("drw-ext-l")
                        .h(22.0)
                        .px(5.0)
                        .center()
                        .radius(4.0)
                        .fill(if el_on { t.accent_soft } else { Color::TRANSPARENT })
                        .hover_fill(t.surface_alt)
                        .cursor(Cursor::Pointer)
                        .child(
                            text("←")
                                .font(TextStyle::new(10.5, 700.0).mono())
                                .color(if el_on { t.accent } else { t.text_muted }),
                        )
                        .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                            tx.instant();
                            st.mutate_selected_drawing(|d| {
                                if let DrawingGeometry::Trendline { extend_left, .. } = &mut d.geometry {
                                    *extend_left = !*extend_left;
                                }
                            });
                        }),
                )
                .child(
                    el()
                        .key("drw-ext-r")
                        .h(22.0)
                        .px(5.0)
                        .center()
                        .radius(4.0)
                        .fill(if er_on { t.accent_soft } else { Color::TRANSPARENT })
                        .hover_fill(t.surface_alt)
                        .cursor(Cursor::Pointer)
                        .child(
                            text("→")
                                .font(TextStyle::new(10.5, 700.0).mono())
                                .color(if er_on { t.accent } else { t.text_muted }),
                        )
                        .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                            tx.instant();
                            st.mutate_selected_drawing(|d| {
                                if let DrawingGeometry::Trendline { extend_right, .. } = &mut d.geometry {
                                    *extend_right = !*extend_right;
                                }
                            });
                        }),
                );
        }
        DrawingGeometry::Fib { extend_right, .. } => {
            let er_on = *extend_right;
            bar = bar.child(sep()).child(
                el()
                    .key("drw-fib-ext")
                    .h(22.0)
                    .px(6.0)
                    .center()
                    .radius(4.0)
                    .fill(if er_on { t.accent_soft } else { Color::TRANSPARENT })
                    .hover_fill(t.surface_alt)
                    .cursor(Cursor::Pointer)
                    .child(
                        text("Ext →")
                            .font(TextStyle::new(9.5, 600.0).mono())
                            .color(if er_on { t.accent } else { t.text_muted }),
                    )
                    .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                        tx.instant();
                        st.mutate_selected_drawing(|d| {
                            if let DrawingGeometry::Fib { extend_right, .. } = &mut d.geometry {
                                *extend_right = !*extend_right;
                            }
                        });
                    }),
            );
        }
        DrawingGeometry::Rect { show_midline, .. } => {
            let mid_on = *show_midline;
            bar = bar.child(sep()).child(
                el()
                    .key("drw-rect-mid")
                    .h(22.0)
                    .px(6.0)
                    .center()
                    .radius(4.0)
                    .fill(if mid_on { t.accent_soft } else { Color::TRANSPARENT })
                    .hover_fill(t.surface_alt)
                    .cursor(Cursor::Pointer)
                    .child(
                        text("Mid")
                            .font(TextStyle::new(9.5, 600.0).mono())
                            .color(if mid_on { t.accent } else { t.text_muted }),
                    )
                    .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                        tx.instant();
                        st.mutate_selected_drawing(|d| {
                            if let DrawingGeometry::Rect { show_midline, .. } = &mut d.geometry {
                                *show_midline = !*show_midline;
                            }
                        });
                    }),
            );
        }
        DrawingGeometry::LongPos { leverage, .. } | DrawingGeometry::ShortPos { leverage, .. } => {
            let lev_lbl = format!("{leverage:.0}x");
            bar = bar.child(sep()).child(
                el()
                    .key("drw-pos-lev")
                    .h(22.0)
                    .px(6.0)
                    .center()
                    .radius(4.0)
                    .fill(t.surface_alt)
                    .hover_fill(t.elevated)
                    .cursor(Cursor::Pointer)
                    .child(text(lev_lbl).font(TextStyle::new(9.5, 700.0).mono()).color(t.accent))
                    .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                        tx.instant();
                        st.mutate_selected_drawing(|d| match &mut d.geometry {
                            DrawingGeometry::LongPos { leverage, .. }
                            | DrawingGeometry::ShortPos { leverage, .. } => {
                                *leverage = match *leverage as u32 {
                                    1 => 3.0,
                                    3 => 5.0,
                                    5 => 10.0,
                                    10 => 20.0,
                                    _ => 1.0,
                                };
                            }
                            _ => {}
                        });
                    }),
            );
        }
        DrawingGeometry::Frvp { row_count, .. } => {
            let rc_lbl = format!("{row_count}r");
            bar = bar.child(sep()).child(
                el()
                    .key("drw-frvp-rows")
                    .h(22.0)
                    .px(6.0)
                    .center()
                    .radius(4.0)
                    .fill(t.surface_alt)
                    .hover_fill(t.elevated)
                    .cursor(Cursor::Pointer)
                    .child(text(rc_lbl).font(TextStyle::new(9.5, 700.0).mono()).color(t.accent))
                    .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                        tx.instant();
                        st.mutate_selected_drawing(|d| {
                            if let DrawingGeometry::Frvp { row_count, .. } = &mut d.geometry {
                                *row_count = match *row_count {
                                    0..=40 => 70,
                                    41..=99 => 120,
                                    100..=180 => 240,
                                    _ => 24,
                                };
                            }
                        });
                    }),
            );
        }
        DrawingGeometry::Text { text: body, .. } => {
            let tid = s.workspace.active_tile_id.clone();
            let did = drw.id.clone();
            let body_c = body.clone();
            bar = bar.child(sep()).child(
                el()
                    .key("drw-edit-text")
                    .h(22.0)
                    .px(7.0)
                    .center()
                    .radius(4.0)
                    .fill(t.surface_alt)
                    .hover_fill(t.elevated)
                    .cursor(Cursor::Pointer)
                    .child(text("Edit").font(TextStyle::new(10.0, 600.0)).color(t.text))
                    .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                        tx.instant();
                        st.text_note_input = TextEdit::new(body_c.clone());
                        st.modal = ActiveModal::EditTextNote {
                            tile_id: tid.clone(),
                            drawing_id: did.clone(),
                        };
                        tx.focus("input-text-note", false);
                    }),
            );
        }
        _ => {}
    }

    let locked = drw.locked;
    bar = bar
        .child(sep())
        .child(
            el()
                .key("drw-btn-clone")
                .size(24.0, 24.0)
                .center()
                .radius(4.0)
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(icon_clone(t.text_muted))
                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.clone_selected_drawing();
                }),
        )
        .child(
            el()
                .key("drw-btn-lock")
                .size(24.0, 24.0)
                .center()
                .radius(4.0)
                .fill(if locked { t.accent_soft } else { Color::TRANSPARENT })
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(icon_lock(if locked { t.accent } else { t.text_muted }, locked))
                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.mutate_selected_drawing(|d| d.locked = !d.locked);
                }),
        )
        .child(
            el()
                .key("drw-btn-delete")
                .size(24.0, 24.0)
                .center()
                .radius(4.0)
                .hover_fill(t.bear.alpha(0.18))
                .cursor(Cursor::Pointer)
                .child(icon_trash(t.bear))
                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.delete_selected_drawing();
                }),
        );

    (bar, bar_x)
}

/// Popout popover anchored cleanly beneath the condensed drawing toolbar:
/// Interactive GPU HSV Color Wheel + Brightness Slider + Swatches, or Width / Style pickers.
fn drawing_popover_card(s: &AppState, drw: &Drawing, bar_x: f32) -> El {
    let t = &s.theme;
    let pop_y = 88.0;

    match s.drawing_popover {
        DrawingPopover::ColorWheel => {
            let [h, sat, val] = s.color_hsv;
            let wheel_size = 156.0_f32;
            let bar_w = 156.0_f32;
            let cur_hex = drw.color.to_uppercase();
            let swatches = [
                "#C084FC", "#FFFFFF", "#FACC15", "#26A69A", "#EF5350", "#38BDF8", "#FB923C", "#94A3B8",
            ];

            let wheel = el()
                .key("drw-color-wheel")
                .instant_changes()
                .motion(Spring::NONE)
                .size(wheel_size, wheel_size)
                .hit()
                .cursor(Cursor::Crosshair)
                .child(color_wheel_el(h, sat, val, wheel_size))
                .on_drag(move |st: &mut AppState, d: &mut Drag, tx: &mut Tx| {
                    tx.instant();
                    let cx = wheel_size * 0.5;
                    let cy = wheel_size * 0.5;
                    let max_r = wheel_size * 0.45;
                    let dx = d.x - cx;
                    let dy = d.y - cy;
                    let hue = (dy.atan2(dx).to_degrees() + 360.0) % 360.0;
                    let new_s = (dx.hypot(dy) / max_r).clamp(0.0, 1.0);
                    let new_v = st.color_hsv[2].max(0.15);
                    match d.phase {
                        Phase::Down => {
                            st.color_hsv = [hue, new_s, new_v];
                            let hex = hsv_to_hex(hue, new_s, new_v);
                            st.set_selected_drawing_color_live(hex, true);
                        }
                        Phase::Move => {
                            st.color_hsv = [hue, new_s, new_v];
                            let hex = hsv_to_hex(hue, new_s, new_v);
                            st.set_selected_drawing_color_live(hex, false);
                        }
                        Phase::Up => {
                            st.commit_selected_drawing_color();
                        }
                    }
                });

            let val_slider = el()
                .key("drw-color-val")
                .instant_changes()
                .motion(Spring::NONE)
                .size(bar_w, 18.0)
                .hit()
                .cursor(Cursor::Pointer)
                .child(brightness_bar_el(h, sat, val, bar_w, 18.0))
                .on_drag(move |st: &mut AppState, d: &mut Drag, tx: &mut Tx| {
                    tx.instant();
                    let new_v = (d.x / bar_w).clamp(0.08, 1.0);
                    let [ch, cs, _] = st.color_hsv;
                    match d.phase {
                        Phase::Down => {
                            st.color_hsv = [ch, cs, new_v];
                            let hex = hsv_to_hex(ch, cs, new_v);
                            st.set_selected_drawing_color_live(hex, true);
                        }
                        Phase::Move => {
                            st.color_hsv = [ch, cs, new_v];
                            let hex = hsv_to_hex(ch, cs, new_v);
                            st.set_selected_drawing_color_live(hex, false);
                        }
                        Phase::Up => {
                            st.commit_selected_drawing_color();
                        }
                    }
                });

            let mut swatch_row = row().w_full().justify_between().center_y();
            for (i, hex) in swatches.iter().enumerate() {
                let is_cur = drw.color.eq_ignore_ascii_case(hex);
                let h_s = (*hex).to_string();
                swatch_row = swatch_row.child(
                    el()
                        .key(format!("drw-sw-{i}"))
                        .size(18.0, 18.0)
                        .center()
                        .radius(9.0)
                        .border(if is_cur { 1.5 } else { 0.0 }, t.text)
                        .cursor(Cursor::Pointer)
                        .child(el().size(12.0, 12.0).radius(6.0).fill(c(hex)).border(0.5, t.border_strong))
                        .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                            tx.instant();
                            let chosen = h_s.clone();
                            st.mutate_selected_drawing(|d| d.color = chosen);
                            st.sync_color_wheel_from_selected();
                        }),
                );
            }

            col()
                .key("drw-popover-color")
                .instant_changes()
                .motion(Spring::NONE)
                .absolute(bar_x, pop_y)
                .w(184.0)
                .padding(12.0)
                .gap(9.0)
                .radius(8.0)
                .fill(t.surface)
                .border(1.0, t.border_strong)
                .child(el().w_full().center().child(wheel))
                .child(el().w_full().center().child(val_slider))
                .child(swatch_row)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(
                            row()
                                .gap(6.0)
                                .center_y()
                                .child(
                                    el()
                                        .size(14.0, 14.0)
                                        .radius(4.0)
                                        .fill(hex_color(&drw.color, t.accent))
                                        .border(0.5, t.border_strong),
                                )
                                .child(
                                    text(cur_hex)
                                        .font(TextStyle::new(10.5, 600.0).mono())
                                        .color(t.text_muted),
                                ),
                        )
                        .child(
                            el()
                                .key("drw-color-done")
                                .h(20.0)
                                .px(7.0)
                                .center()
                                .radius(4.0)
                                .fill(t.surface_alt)
                                .hover_fill(t.elevated)
                                .cursor(Cursor::Pointer)
                                .child(text("Done").font(TextStyle::new(9.5, 600.0)).color(t.text))
                                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                                    tx.instant();
                                    st.drawing_popover = DrawingPopover::None;
                                }),
                        ),
                )
        }
        DrawingPopover::Width => {
            let mut list = row()
                .key("drw-popover-width")
                .instant_changes()
                .motion(Spring::NONE)
                .absolute(bar_x + 28.0, pop_y)
                .px(6.0)
                .py(5.0)
                .gap(4.0)
                .center_y()
                .radius(7.0)
                .continuous_corners()
                .fill(t.surface)
                .border(1.0, t.border_strong)
                .shadow(8.0, 22.0, Color::BLACK.alpha(0.42));
            for w_px in [1.0_f32, 2.0, 3.0, 4.0] {
                let cur = (drw.line_width - w_px).abs() < 0.55;
                let ink = if cur { t.accent } else { t.text };
                list = list.child(
                    row()
                        .key(format!("drw-w-opt-{}", w_px as u32))
                        .h(26.0)
                        .px(7.0)
                        .gap(5.0)
                        .center_y()
                        .radius(4.0)
                        .fill(if cur { t.accent_soft } else { Color::TRANSPARENT })
                        .hover_fill(t.surface_alt)
                        .cursor(Cursor::Pointer)
                        .child(icon_line_style(LineStyleKind::Solid, w_px, ink))
                        .child(
                            text(format!("{}px", w_px as u32))
                                .font(TextStyle::new(10.0, if cur { 700.0 } else { 500.0 }).mono())
                                .color(ink),
                        )
                        .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                            tx.instant();
                            st.mutate_selected_drawing(|d| d.line_width = w_px);
                            st.drawing_popover = DrawingPopover::None;
                        }),
                );
            }
            list
        }
        DrawingPopover::Style => {
            let mut list = row()
                .key("drw-popover-style")
                .instant_changes()
                .motion(Spring::NONE)
                .absolute(bar_x + 62.0, pop_y)
                .px(6.0)
                .py(5.0)
                .gap(4.0)
                .center_y()
                .radius(7.0)
                .continuous_corners()
                .fill(t.surface)
                .border(1.0, t.border_strong)
                .shadow(8.0, 22.0, Color::BLACK.alpha(0.42));
            for (style, lbl) in [
                (LineStyleKind::Solid, "Solid"),
                (LineStyleKind::Dashed, "Dashed"),
                (LineStyleKind::Dotted, "Dotted"),
            ] {
                let cur = drw.line_style == style;
                let ink = if cur { t.accent } else { t.text };
                list = list.child(
                    row()
                        .key(format!("drw-s-opt-{style:?}"))
                        .h(26.0)
                        .px(7.0)
                        .gap(5.0)
                        .center_y()
                        .radius(4.0)
                        .fill(if cur { t.accent_soft } else { Color::TRANSPARENT })
                        .hover_fill(t.surface_alt)
                        .cursor(Cursor::Pointer)
                        .child(icon_line_style(style, 2.0, ink))
                        .child(
                            text(lbl)
                                .font(TextStyle::new(10.0, if cur { 700.0 } else { 500.0 }))
                                .color(ink),
                        )
                        .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                            tx.instant();
                            st.mutate_selected_drawing(|d| d.line_style = style);
                            st.drawing_popover = DrawingPopover::None;
                        }),
                );
            }
            list
        }
        DrawingPopover::None => el().size(0.0, 0.0),
    }
}

fn chart_grid(s: &AppState, cx: &Cx<AppState>) -> El {
    let tiles = s.visible_tiles();
    let active_id = &s.workspace.active_tile_id;
    let build = |idx: usize| {
        let tile = tiles.get(idx).copied().unwrap_or(tiles[0]);
        chart_tile_view(s, cx, tile, tile.id == *active_id)
    };

    match s.workspace.layout {
        LayoutMode::Single => col().key("chart-grid").grow(1.0).shrink().min_w(0.0).min_h(0.0).child(build(0)),
        LayoutMode::SplitH => row()
            .key("chart-grid")
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .min_h(0.0)
            .gap(2.0)
            .child(build(0))
            .child(build(1)),
        LayoutMode::SplitV => col()
            .key("chart-grid")
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .min_h(0.0)
            .gap(2.0)
            .child(build(0))
            .child(build(1)),
        LayoutMode::Quad => col()
            .key("chart-grid")
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .min_h(0.0)
            .gap(2.0)
            .child(row().key("quad-top").grow(1.0).shrink().min_w(0.0).min_h(0.0).gap(2.0).child(build(0)).child(build(1)))
            .child(row().key("quad-bot").grow(1.0).shrink().min_w(0.0).min_h(0.0).gap(2.0).child(build(2)).child(build(3))),
    }
}

fn watchlist_panel(s: &AppState, cx: &Cx<AppState>) -> El {
    let t = &s.theme;
    if !s.workspace.show_watchlist {
        return row()
            .key("watchlist-wrap")
            .h_full()
            .child(el().w(1.0).h_full().fill(t.border))
            .child(
                col()
                    .key("wl-collapsed-rail")
                    .w(24.0)
                    .h_full()
                    .pt(10.0)
                    .center_y()
                    .fill(t.surface)
                    .hover_fill(t.surface_alt)
                    .cursor(Cursor::Pointer)
                    .child(text("«").font(TextStyle::new(13.0, 700.0)).color(t.accent))
                    .on_press(|st: &mut AppState| {
                        st.workspace.show_watchlist = true;
                        st.save_workspace();
                    }),
            );
    }

    let tabs = [
        WatchlistTab::Core,
        WatchlistTab::Widget,
        WatchlistTab::Strike,
        WatchlistTab::TradFi,
        WatchlistTab::Dex,
    ];
    let mut tab_bar = row()
        .w_full()
        .gap(2.0)
        .px(6.0)
        .py(6.0)
        .center_y()
        .scroll_x();
    for tab in tabs {
        let cur = s.watchlist_tab == tab;
        tab_bar = tab_bar.child(
            el()
                .key(format!("wl-tab-{tab:?}"))
                .h(22.0)
                .px(6.0)
                .center()
                .radius(4.0)
                .fill(if cur { t.accent_soft } else { Color::TRANSPARENT })
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(
                    text(tab.label())
                        .font(TextStyle::new(10.0, if cur { 700.0 } else { 500.0 }))
                        .color(if cur { t.accent } else { t.text_muted }),
                )
                .on_press(move |st: &mut AppState| st.watchlist_tab = tab),
        );
    }

    let keys: Vec<String> = match s.watchlist_tab {
        WatchlistTab::Core => s.core_watchlist.clone(),
        WatchlistTab::Widget => s.widget_watchlist.clone(),
        WatchlistTab::Strike => s
            .catalog
            .iter()
            .filter(|m| m.provider == ProviderId::Strike)
            .map(|m| m.key())
            .take(40)
            .collect(),
        WatchlistTab::TradFi => s
            .catalog
            .iter()
            .filter(|m| m.provider == ProviderId::Yahoo)
            .map(|m| m.key())
            .take(40)
            .collect(),
        WatchlistTab::Dex => s
            .catalog
            .iter()
            .filter(|m| m.provider == ProviderId::GeckoTerminal)
            .map(|m| m.key())
            .take(40)
            .collect(),
    };

    let active_key = &s.active_tile().market_key;
    let mut list_col = col()
        .key("wl-scroll")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .px(6.0)
        .pb(8.0)
        .gap(2.0)
        .scroll(ScrollSpec::default());

    for key in keys {
        let market = s.market_for_key(&key);
        let snap = s.tickers.get(&key);
        let is_active = *active_key == key;
        let is_widget = s.widget_watchlist.contains(&key);

        let price_str = snap
            .map(|sn| format_price(sn.last_price, sn.price_decimals))
            .unwrap_or_else(|| "—".into());
        let pct_val = snap.map(|sn| sn.change_pct_24h).unwrap_or(0.0);
        let pct_str = snap
            .map(|sn| format!("{:+.2}%", sn.change_pct_24h))
            .unwrap_or_else(|| "—".into());
        let pct_col = if pct_val >= 0.0 { t.bull } else { t.bear };

        let key_open = key.clone();
        let key_pin = key.clone();
        let star_col = if is_widget {
            if t.is_light { c("#D97706") } else { c("#FACC15") }
        } else {
            t.text_dim
        };

        list_col = list_col.child(
            row()
                .key(format!("wl-row-{key}"))
                .w_full()
                .h(46.0)
                .pl(4.0)
                .pr(7.0)
                .gap(8.0)
                .center_y()
                .radius(5.0)
                .fill(if is_active { t.accent_soft } else { Color::TRANSPARENT })
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(
                    el()
                        .w(2.5)
                        .h(24.0)
                        .radius(1.5)
                        .fill(if is_active { t.accent } else { Color::TRANSPARENT }),
                )
                .child(asset_brand_el(
                    &market.base_asset,
                    s.logo_image_for(&market.base_asset),
                    hex_color(&market.badge_color, t.accent),
                    24.0,
                ))
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(market.symbol.clone())
                                .font(TextStyle::new(11.5, 700.0).mono())
                                .color(if is_active { t.accent } else { t.text })
                                .truncate(),
                        )
                        .child(
                            text(market.provider.as_str().to_uppercase())
                                .font(TextStyle::new(9.0, 500.0).mono())
                                .color(t.text_dim)
                                .truncate(),
                        ),
                )
                .child(
                    col()
                        .gap(1.0)
                        .child(
                            text(price_str)
                                .font(TextStyle::new(11.0, 600.0).mono())
                                .color(t.text)
                                .align(Align::End),
                        )
                        .child(
                            text(pct_str)
                                .font(TextStyle::new(9.5, 600.0).mono())
                                .color(pct_col)
                                .align(Align::End),
                        ),
                )
                .child(
                    el()
                        .key(format!("wl-star-{key}"))
                        .size(20.0, 20.0)
                        .center()
                        .radius(4.0)
                        .hover_fill(t.elevated)
                        .child(icon_star(star_col, is_widget))
                        .on_press(move |st: &mut AppState| st.toggle_widget_token(&key_pin)),
                )
                .on_press(move |st: &mut AppState| st.set_active_market(key_open.clone())),
        );
    }

    let win_w = cx.layout_size("omacharts-root").map(|sz| sz[0]).unwrap_or(1440.0);
    // Always preserve generous chart width even in narrow Hyprland half-screen tiles
    let max_wl = (win_w * 0.36).clamp(180.0, 420.0);
    let wl_w = s.watchlist_width.clamp(180.0, max_wl);

    let resize_sash = el()
        .key("wl-resize-sash")
        .instant_changes()
        .motion(Spring::NONE)
        .w(5.0)
        .h_full()
        .hit()
        .cursor(Cursor::ResizeEw)
        .fill(Color::TRANSPARENT)
        .hover_fill(t.accent.alpha(0.32))
        .center()
        .child(el().w(1.0).h_full().fill(t.border))
        .on_drag(|st: &mut AppState, d: &mut Drag, tx: &mut Tx| {
            tx.instant();
            match d.phase {
                Phase::Down => {
                    st.drag_mode = Some(ChartDragMode::ResizeWatchlist {
                        start_width: st.watchlist_width,
                    });
                }
                Phase::Move => {
                    if let Some(ChartDragMode::ResizeWatchlist { start_width }) = st.drag_mode {
                        st.watchlist_width = (start_width - d.dx).clamp(180.0, 420.0);
                    }
                }
                Phase::Up => {
                    if let Some(ChartDragMode::ResizeWatchlist { start_width }) = st.drag_mode.take()
                        && d.cancelled()
                    {
                        st.watchlist_width = start_width;
                    }
                }
            }
        })
        .on_double_press_tx(|st: &mut AppState, tx: &mut Tx| {
            tx.instant();
            st.watchlist_width = 252.0;
        });

    row()
        .key("watchlist-wrap")
        .h_full()
        .child(resize_sash)
        .child(
            col()
                .key("watchlist-sidebar")
                .w(wl_w)
                .h_full()
                .fill(t.surface)
                .child(
                    row()
                        .w_full()
                        .h(32.0)
                        .px(10.0)
                        .center_y()
                        .justify_between()
                        .child(
                            text("WATCHLIST")
                                .font(TextStyle::new(10.0, 700.0))
                                .color(t.text_muted),
                        )
                        .child(
                            el()
                                .key("wl-close")
                                .size(22.0, 22.0)
                                .center()
                                .radius(4.0)
                                .hover_fill(t.surface_alt)
                                .cursor(Cursor::Pointer)
                                .child(icon_close_sm(t.text_muted))
                                .on_press(|st: &mut AppState| {
                                    st.workspace.show_watchlist = false;
                                    st.save_workspace();
                                }),
                        ),
                )
                .child(el().w_full().h(1.0).fill(t.border))
                .child(tab_bar)
                .child(
                    row()
                        .w_full()
                        .h(20.0)
                        .px(10.0)
                        .center_y()
                        .justify_between()
                        .child(
                            text("SYMBOL")
                                .font(TextStyle::new(9.0, 700.0))
                                .color(t.text_dim),
                        )
                        .child(
                            text("LAST / 24H")
                                .pr(24.0)
                                .font(TextStyle::new(9.0, 700.0))
                                .color(t.text_dim),
                        ),
                )
                .child(el().w_full().h(1.0).mb(2.0).fill(t.border.alpha(0.6)))
                .child(list_col),
        )
}

fn timeframe_popover(s: &AppState) -> El {
    let t = &s.theme;
    let active_tf = s
        .workspace
        .tiles
        .iter()
        .find(|x| x.id == s.workspace.active_tile_id)
        .map(|x| x.timeframe.as_str())
        .unwrap_or("15m");

    let mut minute_tfs: Vec<String> = STANDARD_MINUTE_TIMEFRAMES
        .iter()
        .map(|x| (*x).to_string())
        .collect();
    let mut hour_tfs: Vec<String> = STANDARD_HOUR_TIMEFRAMES
        .iter()
        .map(|x| (*x).to_string())
        .collect();
    let mut day_tfs: Vec<String> = STANDARD_DAY_TIMEFRAMES
        .iter()
        .map(|x| (*x).to_string())
        .collect();

    for ctf in &s.workspace.custom_timeframes {
        match ctf.chars().last() {
            Some('m') => minute_tfs.push(ctf.clone()),
            Some('h') => hour_tfs.push(ctf.clone()),
            _ => day_tfs.push(ctf.clone()),
        }
    }
    sort_timeframes_chronologically(&mut minute_tfs);
    sort_timeframes_chronologically(&mut hour_tfs);
    sort_timeframes_chronologically(&mut day_tfs);

    let build_row = |tf: String| -> El {
        let is_cur = active_tf == tf;
        let is_star = s.workspace.pinned_timeframes.contains(&tf);
        let is_custom = !is_standard_timeframe(&tf);
        let label = format_interval_label(&tf);
        let tf_sel = tf.clone();
        let tf_star = tf.clone();
        let tf_del = tf.clone();

        let mut r = row()
            .key(format!("tf-opt-{tf}"))
            .w_full()
            .h(29.0)
            .px(4.0)
            .center_y()
            .radius(5.0)
            .fill(if is_cur { t.accent_soft } else { Color::TRANSPARENT })
            .hover_fill(t.surface_alt)
            .child(
                row()
                    .key(format!("tf-sel-{tf}"))
                    .grow(1.0)
                    .h_full()
                    .px(6.0)
                    .center_y()
                    .cursor(Cursor::Pointer)
                    .child(
                        text(label)
                            .font(TextStyle::new(12.0, if is_cur { 600.0 } else { 400.0 }))
                            .color(if is_cur { t.accent } else { t.text }),
                    )
                    .on_press(move |st: &mut AppState| {
                        st.set_active_timeframe(tf_sel.clone());
                        st.modal = ActiveModal::None;
                        st.tf_add_open = false;
                    }),
            );

        if is_custom {
            r = r
                .child(
                    text("custom")
                        .font(TextStyle::new(9.0, 500.0).mono())
                        .color(t.text_dim),
                )
                .child(
                    el()
                        .key(format!("tf-del-{tf}"))
                        .size(22.0, 22.0)
                        .center()
                        .radius(4.0)
                        .hover_fill(t.elevated)
                        .cursor(Cursor::Pointer)
                        .child(icon_close_sm(t.text_dim))
                        .on_press(move |st: &mut AppState| st.remove_custom_timeframe(&tf_del)),
                );
        }

        r.child(
            el()
                .key(format!("tf-star-{tf}"))
                .size(24.0, 24.0)
                .center()
                .radius(4.0)
                .hover_fill(t.elevated)
                .cursor(Cursor::Pointer)
                .child(icon_star(
                    if is_star { c("#F5B82E") } else { t.text_dim },
                    is_star,
                ))
                .on_press(move |st: &mut AppState| st.toggle_pin_timeframe(&tf_star)),
        )
    };

    let section_hdr = |key: &'static str, title: &'static str, expanded: bool, on_toggle: fn(&mut AppState)| -> El {
        row()
            .key(key)
            .w_full()
            .h(26.0)
            .px(10.0)
            .center_y()
            .justify_between()
            .radius(4.0)
            .hover_fill(t.surface_alt)
            .cursor(Cursor::Pointer)
            .child(
                text(title)
                    .font(TextStyle::new(9.5, 700.0))
                    .color(t.text_dim),
            )
            .child(icon_chevron_v(t.text_dim, expanded))
            .on_press(on_toggle)
    };

    let mut list_col = col()
        .w_full()
        .h(360.0)
        .px(4.0)
        .py(4.0)
        .gap(1.0)
        .scroll(ScrollSpec::default());

    list_col = list_col.child(section_hdr("tf-hdr-min", "MINUTES", s.tf_sec_minutes_open, |st| {
        st.tf_sec_minutes_open = !st.tf_sec_minutes_open;
    }));
    if s.tf_sec_minutes_open {
        for tf in minute_tfs {
            list_col = list_col.child(build_row(tf));
        }
    }

    list_col = list_col
        .child(el().w_full().h(1.0).my(4.0).fill(t.border))
        .child(section_hdr("tf-hdr-hr", "HOURS", s.tf_sec_hours_open, |st| {
            st.tf_sec_hours_open = !st.tf_sec_hours_open;
        }));
    if s.tf_sec_hours_open {
        for tf in hour_tfs {
            list_col = list_col.child(build_row(tf));
        }
    }

    list_col = list_col
        .child(el().w_full().h(1.0).my(4.0).fill(t.border))
        .child(section_hdr("tf-hdr-day", "DAYS", s.tf_sec_days_open, |st| {
            st.tf_sec_days_open = !st.tf_sec_days_open;
        }));
    if s.tf_sec_days_open {
        for tf in day_tfs {
            list_col = list_col.child(build_row(tf));
        }
    }

    let add_trigger = row()
        .key("btn-toggle-add-tf")
        .w_full()
        .h(34.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(5.0)
        .hover_fill(t.surface_alt)
        .cursor(Cursor::Pointer)
        .child(icon_plus(if s.tf_add_open { t.accent } else { t.text }))
        .child(
            text("Add custom interval...")
                .font(TextStyle::new(12.0, 500.0))
                .color(if s.tf_add_open { t.accent } else { t.text }),
        )
        .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
            st.tf_add_open = !st.tf_add_open;
            if st.tf_add_open {
                tx.focus("input-custom-tf", false);
            }
        });

    let mut card = col()
        .absolute(260.0, 44.0)
        .w(244.0)
        .py(4.0)
        .radius(t.corner_radius)
        .fill(t.surface)
        .border(1.0, t.border_strong)
        .child(el().w_full().px(4.0).child(add_trigger));

    if s.tf_add_open {
        let custom_bar = row()
            .w_full()
            .px(10.0)
            .py(6.0)
            .gap(6.0)
            .center_y()
            .fill(t.surface_alt.alpha(0.55))
            .child(
                text_input(&s.custom_tf_input, TextStyle::new(11.5, 500.0).mono())
                    .key("input-custom-tf")
                    .single_line()
                    .placeholder("7m, 20m, 45m, 3h, 2d", t.text_dim)
                    .color(t.text)
                    .grow(1.0)
                    .h(28.0)
                    .px(8.0)
                    .align_y(Align::Center)
                    .radius(4.0)
                    .fill(t.bg)
                    .border(1.0, t.border_strong)
                    .on_edit(|st: &mut AppState| &mut st.custom_tf_input)
                    .on_submit(|st: &mut AppState, _| {
                        let v = st.custom_tf_input.text.clone();
                        st.add_custom_timeframe(&v);
                    }),
            )
            .child(
                el()
                    .key("btn-add-tf")
                    .h(28.0)
                    .px(10.0)
                    .center()
                    .radius(4.0)
                    .fill(t.accent)
                    .cursor(Cursor::Pointer)
                    .child(text("Add").font(TextStyle::new(11.0, 700.0)).color(t.accent_fg))
                    .on_press(|st: &mut AppState| {
                        let v = st.custom_tf_input.text.clone();
                        st.add_custom_timeframe(&v);
                    }),
            );
        card = card.child(custom_bar);
    }

    card = card
        .child(el().w_full().h(1.0).fill(t.border))
        .child(list_col);

    modal_scrim(s, card)
}

fn symbol_search_modal(s: &AppState) -> El {
    let t = &s.theme;

    let search_field = row()
        .w_full()
        .h(36.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .fill(t.bg)
        .border(1.0, t.accent.alpha(0.65))
        .child(icon_search(t.text_dim))
        .child(
            text_input(&s.search_input, TextStyle::new(12.5, 500.0).mono())
                .key("input-symbol-search")
                .single_line()
                .placeholder("Search crypto, Cardano DEX, NVDA, SPY, EURUSD, Gold…", t.text_dim)
                .color(t.text)
                .grow(1.0)
                .h(32.0)
                .align_y(Align::Center)
                .on_edit(|st: &mut AppState| &mut st.search_input)
                .on_input_change(|st: &mut AppState, _| st.trigger_search())
                .on_submit(|st: &mut AppState, _| {
                    if let Some(first) = st.search_results.first().cloned() {
                        st.set_active_market(first.key());
                        st.modal = ActiveModal::None;
                    }
                }),
        );

    let mut list = col()
        .w_full()
        .h(360.0)
        .gap(3.0)
        .scroll(ScrollSpec::default());

    for (idx_sr, m) in s.search_results.iter().take(45).enumerate() {
        let key = m.key();
        let key_open = key.clone();
        let key_pin = key.clone();
        let is_widget = s.widget_watchlist.contains(&key);
        let is_first = idx_sr == 0;
        let star_col = if is_widget {
            if t.is_light { c("#D97706") } else { c("#FACC15") }
        } else {
            t.text_dim
        };
        let m_clone: MarketInfo = m.clone();

        list = list.child(
            row()
                .key(format!("sr-{key}"))
                .w_full()
                .h(40.0)
                .px(10.0)
                .gap(10.0)
                .center_y()
                .radius(5.0)
                .fill(if is_first { t.accent_soft.alpha(0.55) } else { Color::TRANSPARENT })
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(asset_brand_el(
                    &m.base_asset,
                    s.logo_image_for(&m.base_asset),
                    hex_color(&m.badge_color, t.accent),
                    22.0,
                ))
                .child(
                    text(m.symbol.clone())
                        .font(TextStyle::new(12.0, 700.0).mono())
                        .color(if is_first { t.accent } else { t.text })
                        .w(125.0)
                        .truncate(),
                )
                .child(
                    text(m.display_name.clone())
                        .font(TextStyle::new(11.0, 400.0))
                        .color(t.text_muted)
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .truncate(),
                )
                .child(
                    el()
                        .px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(t.elevated)
                        .child(
                            text(format!("{} · {}", m.provider.as_str().to_uppercase(), m.asset_class.label()))
                                .font(TextStyle::new(9.0, 600.0).mono())
                                .color(t.accent),
                        ),
                )
                .child(
                    el()
                        .size(24.0, 24.0)
                        .center()
                        .radius(4.0)
                        .hover_fill(t.elevated)
                        .child(icon_star(star_col, is_widget))
                        .on_press(move |st: &mut AppState| st.toggle_widget_token(&key_pin)),
                )
                .on_press(move |st: &mut AppState| {
                    if !st.catalog.iter().any(|x| x.key() == key_open) {
                        st.catalog.push(m_clone.clone());
                    }
                    st.set_active_market(key_open.clone());
                    st.modal = ActiveModal::None;
                }),
        );
    }

    modal_scrim(
        s,
        col()
            .w(620.0)
            .padding(14.0)
            .gap(10.0)
            .radius(t.corner_radius + 2.0)
            .fill(t.surface)
            .border(1.0, t.border_strong)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .center_y()
                    .child(
                        text("Global Market Search · 9 Free Keyless Streams")
                            .font(TextStyle::new(13.0, 700.0))
                            .color(t.text),
                    )
                    .child(close_btn(t)),
            )
            .child(search_field)
            .child(list),
    )
}

struct IndicatorCatalogRow {
    id: &'static str,
    key: &'static str,
    name: &'static str,
    aliases: &'static str,
    category: IndicatorTab,
    type_tag: &'static str,
    has_settings: bool,
    is_active: fn(&IndicatorConfig) -> bool,
    on_toggle: fn(&mut AppState),
}

const INDICATOR_CATALOG: &[IndicatorCatalogRow] = &[
    IndicatorCatalogRow {
        id: "vrvp",
        key: "ind-row-vrvp",
        name: "Visible Range Volume Profile (VRVP)",
        aliases: "volume profile poc vah val rows liquidity",
        category: IndicatorTab::VolumeProfile,
        type_tag: "Profile",
        has_settings: true,
        is_active: |c| c.vrvp.enabled,
        on_toggle: |st| {
            st.workspace.indicators.vrvp.enabled = !st.workspace.indicators.vrvp.enabled;
            st.save_workspace();
        },
    },
    IndicatorCatalogRow {
        id: "volume",
        key: "ind-row-volume",
        name: "Volume",
        aliases: "vol bars histogram",
        category: IndicatorTab::VolumeProfile,
        type_tag: "Volume",
        has_settings: true,
        is_active: |c| c.show_volume_bars,
        on_toggle: |st| {
            st.workspace.indicators.show_volume_bars = !st.workspace.indicators.show_volume_bars;
            st.save_workspace();
        },
    },
    IndicatorCatalogRow {
        id: "ema",
        key: "ind-row-ema",
        name: "Moving Average Exponential (EMA)",
        aliases: "ema 20 50 100 200 ribbon",
        category: IndicatorTab::Overlays,
        type_tag: "Overlay",
        has_settings: true,
        is_active: |c| c.emas.iter().any(|e| e.visible),
        on_toggle: |st| {
            let any_on = st.workspace.indicators.emas.iter().any(|e| e.visible);
            for e in &mut st.workspace.indicators.emas {
                e.visible = !any_on;
            }
            st.recompute_all_indicators();
        },
    },
    IndicatorCatalogRow {
        id: "sma",
        key: "ind-row-sma",
        name: "Moving Average Simple (SMA)",
        aliases: "sma ma 20 50 200",
        category: IndicatorTab::Overlays,
        type_tag: "Overlay",
        has_settings: true,
        is_active: |c| c.smas.iter().any(|x| x.visible),
        on_toggle: |st| {
            if st.workspace.indicators.smas.is_empty() {
                st.workspace.indicators.smas = vec![
                    SmaConfig { id: "sma-20".into(), period: 20, color: "#FACC15".into(), line_width: 1.4, source: PriceSource::Close, visible: true },
                    SmaConfig { id: "sma-50".into(), period: 50, color: "#34D399".into(), line_width: 1.6, source: PriceSource::Close, visible: true },
                    SmaConfig { id: "sma-200".into(), period: 200, color: "#A78BFA".into(), line_width: 1.8, source: PriceSource::Close, visible: true },
                ];
            } else {
                let any_on = st.workspace.indicators.smas.iter().any(|x| x.visible);
                for x in &mut st.workspace.indicators.smas {
                    x.visible = !any_on;
                }
            }
            st.recompute_all_indicators();
        },
    },
    IndicatorCatalogRow {
        id: "bollinger",
        key: "ind-row-bollinger",
        name: "Bollinger Bands (BB)",
        aliases: "bb bands volatility",
        category: IndicatorTab::Overlays,
        type_tag: "Overlay",
        has_settings: true,
        is_active: |c| c.bollinger.enabled,
        on_toggle: |st| {
            st.workspace.indicators.bollinger.enabled = !st.workspace.indicators.bollinger.enabled;
            st.recompute_all_indicators();
        },
    },
    IndicatorCatalogRow {
        id: "vwap",
        key: "ind-row-vwap",
        name: "VWAP (Session + ±1σ / ±2σ Bands)",
        aliases: "vwap volume weighted average price session",
        category: IndicatorTab::Overlays,
        type_tag: "Overlay",
        has_settings: true,
        is_active: |c| c.vwap.enabled,
        on_toggle: |st| {
            st.workspace.indicators.vwap.enabled = !st.workspace.indicators.vwap.enabled;
            st.recompute_all_indicators();
        },
    },
    IndicatorCatalogRow {
        id: "supertrend",
        key: "ind-row-supertrend",
        name: "Supertrend",
        aliases: "supertrend trend atr flip",
        category: IndicatorTab::Overlays,
        type_tag: "Overlay",
        has_settings: true,
        is_active: |c| c.supertrend.enabled,
        on_toggle: |st| {
            st.workspace.indicators.supertrend.enabled = !st.workspace.indicators.supertrend.enabled;
            st.recompute_all_indicators();
        },
    },
    IndicatorCatalogRow {
        id: "ichimoku",
        key: "ind-row-ichimoku",
        name: "Ichimoku Cloud",
        aliases: "ichimoku kumo tenkan kijun senkou",
        category: IndicatorTab::Overlays,
        type_tag: "Overlay",
        has_settings: true,
        is_active: |c| c.ichimoku.enabled,
        on_toggle: |st| {
            st.workspace.indicators.ichimoku.enabled = !st.workspace.indicators.ichimoku.enabled;
            st.recompute_all_indicators();
        },
    },
    IndicatorCatalogRow {
        id: "psar",
        key: "ind-row-psar",
        name: "Parabolic SAR",
        aliases: "psar sar stop reverse dots",
        category: IndicatorTab::Overlays,
        type_tag: "Overlay",
        has_settings: true,
        is_active: |c| c.psar.enabled,
        on_toggle: |st| {
            st.workspace.indicators.psar.enabled = !st.workspace.indicators.psar.enabled;
            st.recompute_all_indicators();
        },
    },
    IndicatorCatalogRow {
        id: "keltner",
        key: "ind-row-keltner",
        name: "Keltner Channels (KC)",
        aliases: "kc keltner channel atr",
        category: IndicatorTab::Overlays,
        type_tag: "Overlay",
        has_settings: true,
        is_active: |c| c.keltner.enabled,
        on_toggle: |st| {
            st.workspace.indicators.keltner.enabled = !st.workspace.indicators.keltner.enabled;
            st.recompute_all_indicators();
        },
    },
    IndicatorCatalogRow {
        id: "vmc",
        key: "osc-toggle-vmc",
        name: "VMC Cipher B + Divergences",
        aliases: "market cipher b wavetrend wt mfi money flow vu man chu",
        category: IndicatorTab::Oscillators,
        type_tag: "Oscillator",
        has_settings: true,
        is_active: |c| c.vmc.enabled,
        on_toggle: |st| {
            st.workspace.indicators.vmc.enabled = !st.workspace.indicators.vmc.enabled;
            st.recompute_all_indicators();
        },
    },
    IndicatorCatalogRow {
        id: "rsi",
        key: "osc-toggle-rsi",
        name: "Relative Strength Index (RSI)",
        aliases: "rsi 14 wilder overbought oversold",
        category: IndicatorTab::Oscillators,
        type_tag: "Oscillator",
        has_settings: true,
        is_active: |c| c.rsi_pane.enabled,
        on_toggle: |st| {
            st.workspace.indicators.rsi_pane.enabled = !st.workspace.indicators.rsi_pane.enabled;
            st.recompute_all_indicators();
        },
    },
    IndicatorCatalogRow {
        id: "macd",
        key: "osc-toggle-macd",
        name: "MACD (12, 26, 9)",
        aliases: "macd moving average convergence divergence histogram",
        category: IndicatorTab::Oscillators,
        type_tag: "Oscillator",
        has_settings: true,
        is_active: |c| c.macd.enabled,
        on_toggle: |st| {
            st.workspace.indicators.macd.enabled = !st.workspace.indicators.macd.enabled;
            st.recompute_all_indicators();
        },
    },
    IndicatorCatalogRow {
        id: "stochrsi",
        key: "osc-toggle-stochrsi",
        name: "Stochastic RSI",
        aliases: "stoch rsi k d momentum",
        category: IndicatorTab::Oscillators,
        type_tag: "Oscillator",
        has_settings: true,
        is_active: |c| c.stoch_rsi_pane.enabled,
        on_toggle: |st| {
            st.workspace.indicators.stoch_rsi_pane.enabled = !st.workspace.indicators.stoch_rsi_pane.enabled;
            st.recompute_all_indicators();
        },
    },
    IndicatorCatalogRow {
        id: "squeeze",
        key: "osc-toggle-squeeze",
        name: "Squeeze Momentum Indicator [LazyBear]",
        aliases: "sqzmom squeeze lazybear ttm",
        category: IndicatorTab::Oscillators,
        type_tag: "Oscillator",
        has_settings: true,
        is_active: |c| c.squeeze.enabled,
        on_toggle: |st| {
            st.workspace.indicators.squeeze.enabled = !st.workspace.indicators.squeeze.enabled;
            st.recompute_all_indicators();
        },
    },
    IndicatorCatalogRow {
        id: "atr",
        key: "osc-toggle-atr",
        name: "Average True Range (ATR)",
        aliases: "atr volatility range",
        category: IndicatorTab::Oscillators,
        type_tag: "Oscillator",
        has_settings: true,
        is_active: |c| c.atr.enabled,
        on_toggle: |st| {
            st.workspace.indicators.atr.enabled = !st.workspace.indicators.atr.enabled;
            st.recompute_all_indicators();
        },
    },
    IndicatorCatalogRow {
        id: "adx",
        key: "osc-toggle-adx",
        name: "Average Directional Index (ADX / DMI)",
        aliases: "adx dmi di trend strength",
        category: IndicatorTab::Oscillators,
        type_tag: "Oscillator",
        has_settings: true,
        is_active: |c| c.adx.enabled,
        on_toggle: |st| {
            st.workspace.indicators.adx.enabled = !st.workspace.indicators.adx.enabled;
            st.recompute_all_indicators();
        },
    },
    IndicatorCatalogRow {
        id: "cvd",
        key: "osc-toggle-cvd",
        name: "Cumulative Volume Delta (CVD)",
        aliases: "cvd delta orderflow footprint",
        category: IndicatorTab::Oscillators,
        type_tag: "Oscillator",
        has_settings: true,
        is_active: |c| c.cvd.enabled,
        on_toggle: |st| {
            st.workspace.indicators.cvd.enabled = !st.workspace.indicators.cvd.enabled;
            st.recompute_all_indicators();
        },
    },
];

/// Clean, flat TradingView-style "Indicators, Metrics & Strategies" dialog — zero boxy cards,
/// full-width instant search, flat category rail, and crisp flat Inputs/Style inspector.
fn indicator_settings_modal(s: &AppState) -> El {
    let t = &s.theme;
    let ind = &s.workspace.indicators;
    let cur_tab = s.indicator_tab;
    let q = s.indicator_search_input.text.trim().to_ascii_lowercase();

    let active_total = INDICATOR_CATALOG.iter().filter(|r| (r.is_active)(ind)).count();
    let fav_total = ind.favorite_indicators.len();

    let nav_item = |tab: IndicatorTab, lbl: &'static str, count: Option<usize>| {
        let active = cur_tab == tab && s.indicator_settings_id.is_none();
        let mut r = row()
            .key(format!("ind-tab-{tab:?}"))
            .instant_changes()
            .motion(Spring::NONE)
            .w_full()
            .h(32.0)
            .pr(12.0)
            .center_y()
            .fill(if active { t.surface_alt } else { Color::TRANSPARENT })
            .hover_fill(t.surface_alt)
            .cursor(Cursor::Pointer)
            .child(
                el().w(2.5)
                    .h_full()
                    .fill(if active { t.accent } else { Color::TRANSPARENT }),
            )
            .child(
                text(lbl)
                    .pl(12.0)
                    .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }))
                    .color(if active { t.text } else { t.text_muted })
                    .grow(1.0),
            );
        if let Some(n) = count
            && n > 0
        {
            r = r.child(
                text(n.to_string())
                    .font(TextStyle::new(10.0, 600.0).mono())
                    .color(if active { t.accent } else { t.text_dim }),
            );
        }
        r.on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
            tx.instant();
            st.indicator_tab = tab;
            st.indicator_settings_id = None;
        })
    };

    let sidebar = col()
        .w(162.0)
        .h_full()
        .py(8.0)
        .gap(1.0)
        .child(nav_item(IndicatorTab::Favorites, "Favorites", Some(fav_total)))
        .child(nav_item(IndicatorTab::Active, "Active", Some(active_total)))
        .child(el().w_full().h(1.0).my(6.0).fill(t.border))
        .child(nav_item(IndicatorTab::All, "All Indicators", None))
        .child(nav_item(IndicatorTab::Overlays, "Technicals", None))
        .child(nav_item(IndicatorTab::Oscillators, "Oscillators", None))
        .child(nav_item(IndicatorTab::VolumeProfile, "Volume Profile", None))
        .child(el().w_full().h(1.0).my(6.0).fill(t.border))
        .child(
            row()
                .key("ind-sidebar-axis")
                .w_full()
                .h(30.0)
                .px(14.0)
                .gap(6.0)
                .center_y()
                .fill(if s.indicator_settings_id.as_deref() == Some("axis") {
                    t.surface_alt
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(icon_gear(t.text_muted))
                .child(
                    text("Chart & Axis")
                        .font(TextStyle::new(11.5, 500.0))
                        .color(t.text_muted),
                )
                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.indicator_settings_id = Some("axis".into());
                }),
        )
        .child(spacer())
        .child(
            el()
                .key("ind-reset-all")
                .w_full()
                .h(30.0)
                .px(14.0)
                .align_y(Align::Center)
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(
                    text("Reset Defaults")
                        .font(TextStyle::new(11.0, 500.0))
                        .color(t.text_dim),
                )
                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.workspace.indicators = IndicatorConfig::default();
                    st.vrvp_rows_input = TextEdit::new(st.workspace.indicators.vrvp.row_count.to_string());
                    st.recompute_all_indicators();
                }),
        );

    let right_pane: El = if let Some(ref cfg_id) = s.indicator_settings_id {
        indicator_inspector_pane(s, cfg_id)
    } else {
        let mut list = col()
            .key("ind-list-scroll")
            .w_full()
            .grow(1.0)
            .shrink()
            .min_h(0.0)
            .scroll(ScrollSpec::default());

        let mut shown = 0usize;
        for item in INDICATOR_CATALOG {
            let is_fav = ind.favorite_indicators.iter().any(|f| f == item.id);
            let is_on = (item.is_active)(ind);
            let matches_tab = if !q.is_empty() {
                true
            } else {
                match cur_tab {
                    IndicatorTab::Favorites => is_fav,
                    IndicatorTab::Active => is_on,
                    IndicatorTab::All => true,
                    other => item.category == other,
                }
            };
            let matches_query = q.is_empty()
                || item.name.to_ascii_lowercase().contains(&q)
                || item.aliases.contains(&q)
                || item.type_tag.to_ascii_lowercase().contains(&q);
            if !matches_tab || !matches_query {
                continue;
            }
            shown += 1;

            let id_fav = item.id;
            let id_cfg = item.id;
            let toggle_fn = item.on_toggle;

            // Quiet inline parameter summary where genuinely useful (e.g. VRVP 240 rows)
            let param_hint: Option<String> = match item.id {
                "vrvp" => Some(format!("{} rows", ind.vrvp.row_count)),
                "ema" => {
                    let periods: Vec<String> = ind
                        .emas
                        .iter()
                        .filter(|e| e.visible)
                        .map(|e| e.period.to_string())
                        .collect();
                    if periods.is_empty() { None } else { Some(periods.join(" / ")) }
                }
                _ => None,
            };

            let mut row_el = row()
                .key(item.key)
                .instant_changes()
                .motion(Spring::NONE)
                .w_full()
                .h(34.0)
                .px(12.0)
                .gap(8.0)
                .center_y()
                .fill(Color::TRANSPARENT)
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(
                    el()
                        .key(format!("ind-fav-{}", item.id))
                        .size(22.0, 22.0)
                        .center()
                        .radius(3.0)
                        .hover_fill(t.elevated)
                        .child(
                            text(if is_fav { "★" } else { "☆" })
                                .font(TextStyle::new(12.0, 600.0))
                                .color(if is_fav { c("#FACC15") } else { t.text_dim }),
                        )
                        .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                            tx.instant();
                            st.toggle_favorite_indicator(id_fav);
                        }),
                )
                .child(
                    text(item.name)
                        .font(TextStyle::new(12.0, if is_on { 600.0 } else { 500.0 }))
                        .color(if is_on { t.text } else { t.text_muted }),
                );

            if let Some(hint) = param_hint {
                row_el = row_el.child(
                    text(hint)
                        .font(TextStyle::new(10.0, 500.0).mono())
                        .color(t.text_dim),
                );
            }

            row_el = row_el.child(spacer()).child(
                text(item.type_tag)
                    .font(TextStyle::new(10.0, 500.0))
                    .color(t.text_dim),
            );

            if is_on {
                row_el = row_el.child(
                    text("✓")
                        .w(14.0)
                        .align(Align::Center)
                        .font(TextStyle::new(11.5, 700.0))
                        .color(t.accent),
                );
            } else {
                row_el = row_el.child(el().w(14.0).h(1.0));
            }

            if let Some(alert_kind) = match item.id {
                "ema" => Some(AlertIndicatorKind::EmaPrice),
                "vrvp" => Some(AlertIndicatorKind::Vrvp),
                "vmc" => Some(AlertIndicatorKind::VmcSignal),
                "rsi" => Some(AlertIndicatorKind::RsiThreshold),
                "supertrend" => Some(AlertIndicatorKind::SupertrendFlip),
                _ => None,
            } {
                row_el = row_el.child(
                    el()
                        .key(format!("ind-al-{}", item.id))
                        .size(24.0, 24.0)
                        .center()
                        .radius(4.0)
                        .hover_fill(t.elevated)
                        .cursor(Cursor::Pointer)
                        .child(icon_bell(t.text_muted, false))
                        .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                            tx.instant();
                            st.open_indicator_alarm(alert_kind);
                        }),
                );
            } else {
                // Keep TYPE & checkmark columns laser-aligned across all 18 rows
                row_el = row_el.child(el().w(24.0).h(1.0));
            }

            if item.has_settings {
                row_el = row_el.child(
                    el()
                        .key(format!("ind-cfg-{}", item.id))
                        .size(24.0, 24.0)
                        .center()
                        .radius(4.0)
                        .hover_fill(t.elevated)
                        .cursor(Cursor::Pointer)
                        .child(icon_gear(t.text_muted))
                        .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                            tx.instant();
                            st.indicator_settings_id = Some(id_cfg.to_string());
                            if id_cfg == "vrvp" {
                                st.vrvp_rows_input = TextEdit::new(
                                    st.workspace.indicators.vrvp.row_count.to_string(),
                                );
                            }
                        }),
                );
            } else {
                row_el = row_el.child(el().w(24.0).h(1.0));
            }

            list = list.child(row_el.on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                tx.instant();
                toggle_fn(st);
            }));
        }

        if shown == 0 {
            list = list.child(
                el().w_full()
                    .py(36.0)
                    .center()
                    .child(
                        text("No matching indicators")
                            .font(TextStyle::new(12.0, 500.0))
                            .color(t.text_dim),
                    ),
            );
        }

        col()
            .grow(1.0)
            .shrink()
            .h_full()
            .min_h(0.0)
            .child(
                row()
                    .w_full()
                    .h(26.0)
                    .px(14.0)
                    .center_y()
                    .justify_between()
                    .child(
                        text("SCRIPT NAME")
                            .pl(28.0)
                            .font(TextStyle::new(9.5, 700.0))
                            .color(t.text_dim),
                    )
                    .child(
                        text("TYPE")
                            .pr(76.0)
                            .font(TextStyle::new(9.5, 700.0))
                            .color(t.text_dim),
                    ),
            )
            .child(el().w_full().h(1.0).fill(t.border))
            .child(list)
    };

    let search_bar = row()
        .w_full()
        .h(40.0)
        .px(14.0)
        .gap(8.0)
        .center_y()
        .child(icon_search(t.text_dim))
        .child(
            text_input(&s.indicator_search_input, TextStyle::new(12.5, 500.0))
                .key("input-indicator-search")
                .label("Search indicators")
                .single_line()
                .placeholder("Search", t.text_dim)
                .color(t.text)
                .grow(1.0)
                .h(30.0)
                .align_y(Align::Center)
                .on_edit(|st: &mut AppState| &mut st.indicator_search_input)
                .on_input_change(|st: &mut AppState, _| {
                    st.indicator_settings_id = None;
                }),
        )
        .child(if !q.is_empty() {
            el()
                .size(22.0, 22.0)
                .center()
                .radius(4.0)
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(icon_close_sm(t.text_dim))
                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.indicator_search_input = TextEdit::default();
                })
        } else {
            el().size(1.0, 1.0)
        });

    modal_scrim(
        s,
        col()
            .key("ind-modal-window")
            .instant_changes()
            .motion(Spring::NONE)
            .w(680.0)
            .h(510.0)
            .radius(6.0)
            .fill(t.surface)
            .border(1.0, t.border_strong)
            .child(
                row()
                    .w_full()
                    .h(44.0)
                    .px(16.0)
                    .justify_between()
                    .center_y()
                    .child(
                        text("Indicators, Metrics & Strategies")
                            .font(TextStyle::new(14.0, 600.0))
                            .color(t.text),
                    )
                    .child(close_btn(t)),
            )
            .child(el().w_full().h(1.0).fill(t.border))
            .child(search_bar)
            .child(el().w_full().h(1.0).fill(t.border))
            .child(
                row()
                    .w_full()
                    .grow(1.0)
                    .shrink()
                    .min_h(0.0)
                    .child(sidebar)
                    .child(el().w(1.0).h_full().fill(t.border))
                    .child(right_pane),
            ),
    )
}

/// Clean flat TradingView Inputs / Style inspector panel inside the Indicators dialog (zero card boxes!).
fn indicator_inspector_pane(s: &AppState, cfg_id: &str) -> El {
    let t = &s.theme;
    let ind = &s.workspace.indicators;

    let form_row = |label: &'static str, control: El| {
        row()
            .w_full()
            .h(36.0)
            .px(14.0)
            .center_y()
            .justify_between()
            .child(text(label).font(TextStyle::new(12.0, 500.0)).color(t.text))
            .child(control)
    };

    let flat_check = |key: &'static str, checked: bool, on_click: fn(&mut AppState)| {
        el()
            .key(key)
            .instant_changes()
            .motion(Spring::NONE)
            .h(24.0)
            .px(10.0)
            .center()
            .radius(4.0)
            .fill(if checked { t.accent_soft } else { Color::TRANSPARENT })
            .hover_fill(t.surface_alt)
            .border(1.0, if checked { t.accent } else { t.border_strong })
            .cursor(Cursor::Pointer)
            .child(
                text(if checked { "On" } else { "Off" })
                    .font(TextStyle::new(10.5, 600.0).mono())
                    .color(if checked { t.accent } else { t.text_dim }),
            )
            .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                tx.instant();
                on_click(st);
            })
    };

    let seg_btn = |key: String, label: &'static str, active: bool, on_click: fn(&mut AppState)| {
        el()
            .key(key)
            .instant_changes()
            .motion(Spring::NONE)
            .h(24.0)
            .px(8.0)
            .center()
            .radius(3.0)
            .fill(if active { t.accent_soft } else { Color::TRANSPARENT })
            .hover_fill(t.surface_alt)
            .border(0.5, if active { t.accent } else { t.border })
            .cursor(Cursor::Pointer)
            .child(
                text(label)
                    .font(TextStyle::new(10.5, if active { 700.0 } else { 500.0 }).mono())
                    .color(if active { t.accent } else { t.text_muted }),
            )
            .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                tx.instant();
                on_click(st);
            })
    };

    let title = match cfg_id {
        "vrvp" => "Visible Range Volume Profile (VRVP)",
        "ema" => "Moving Average Exponential (EMA)",
        "sma" => "Moving Average Simple (SMA)",
        "bollinger" => "Bollinger Bands (BB)",
        "vwap" => "VWAP (Session)",
        "supertrend" => "Supertrend",
        "ichimoku" => "Ichimoku Cloud",
        "psar" => "Parabolic SAR",
        "keltner" => "Keltner Channels (KC)",
        "vmc" => "VMC Cipher B + Divergences",
        "rsi" => "Relative Strength Index (RSI)",
        "macd" => "MACD",
        "stochrsi" => "Stochastic RSI",
        "squeeze" => "Squeeze Momentum [LazyBear]",
        "atr" => "Average True Range (ATR)",
        "adx" => "ADX / DMI",
        "cvd" => "Cumulative Volume Delta (CVD)",
        "volume" => "Volume Bars & Axis",
        _ => "Chart Display & Price Axis",
    };

    let int_stepper = |key_prefix: &'static str,
                       val_str: String,
                       on_dec: fn(&mut AppState),
                       on_inc: fn(&mut AppState)| {
        row()
            .gap(4.0)
            .center_y()
            .child(
                el()
                    .key(format!("{key_prefix}-dec"))
                    .size(24.0, 24.0)
                    .center()
                    .radius(3.0)
                    .fill(t.bg)
                    .hover_fill(t.surface_alt)
                    .border(0.5, t.border_strong)
                    .cursor(Cursor::Pointer)
                    .child(text("−").font(TextStyle::new(12.0, 700.0)).color(t.text))
                    .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                        tx.instant();
                        on_dec(st);
                        st.recompute_all_indicators();
                    }),
            )
            .child(
                text(val_str)
                    .w(44.0)
                    .align(Align::Center)
                    .font(TextStyle::new(11.5, 600.0).mono())
                    .color(t.text),
            )
            .child(
                el()
                    .key(format!("{key_prefix}-inc"))
                    .size(24.0, 24.0)
                    .center()
                    .radius(3.0)
                    .fill(t.bg)
                    .hover_fill(t.surface_alt)
                    .border(0.5, t.border_strong)
                    .cursor(Cursor::Pointer)
                    .child(text("+").font(TextStyle::new(12.0, 700.0)).color(t.text))
                    .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                        tx.instant();
                        on_inc(st);
                        st.recompute_all_indicators();
                    }),
            )
    };

    let color_picker = |key_prefix: &'static str,
                        cur_hex: &str,
                        setter: fn(&mut AppState, String)| {
        let palette = ["#C084FC", "#FFFFFF", "#EF4444", "#F59E0B", "#26A69A", "#38BDF8"];
        let mut r = row().gap(5.0).center_y();
        for (i, hex) in palette.iter().enumerate() {
            let active = cur_hex.eq_ignore_ascii_case(hex);
            let h = (*hex).to_string();
            r = r.child(
                el()
                    .key(format!("{key_prefix}-c-{i}"))
                    .size(18.0, 18.0)
                    .center()
                    .radius(9.0)
                    .border(if active { 1.5 } else { 0.0 }, t.text)
                    .cursor(Cursor::Pointer)
                    .child(el().size(12.0, 12.0).radius(6.0).fill(c(hex)).border(0.5, t.border_strong))
                    .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                        tx.instant();
                        setter(st, h.clone());
                        st.recompute_all_indicators();
                    }),
            );
        }
        r
    };

    let mut fields = col()
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .py(4.0)
        .scroll(ScrollSpec::default());

    match cfg_id {
        "vrvp" => {
            let vrvp = &ind.vrvp;
            let row_ctrl = row()
                .gap(4.0)
                .center_y()
                .child(
                    el()
                        .key("vrvp-rows-dec")
                        .size(24.0, 24.0)
                        .center()
                        .radius(3.0)
                        .fill(t.bg)
                        .hover_fill(t.surface_alt)
                        .border(0.5, t.border_strong)
                        .cursor(Cursor::Pointer)
                        .child(text("−").font(TextStyle::new(12.0, 700.0)).color(t.text))
                        .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                            tx.instant();
                            let cur = st.workspace.indicators.vrvp.row_count;
                            st.set_vrvp_rows(cur.saturating_sub(10).max(8));
                        }),
                )
                .child(
                    text_input(&s.vrvp_rows_input, TextStyle::new(11.5, 600.0).mono())
                        .key("input-vrvp-rows")
                        .single_line()
                        .w(54.0)
                        .h(24.0)
                        .px(6.0)
                        .align_y(Align::Center)
                        .radius(3.0)
                        .fill(t.bg)
                        .border(1.0, t.border_strong)
                        .color(t.text)
                        .on_edit(|st: &mut AppState| &mut st.vrvp_rows_input)
                        .on_submit(|st: &mut AppState, _| st.apply_vrvp_rows_input()),
                )
                .child(
                    el()
                        .key("vrvp-rows-inc")
                        .size(24.0, 24.0)
                        .center()
                        .radius(3.0)
                        .fill(t.bg)
                        .hover_fill(t.surface_alt)
                        .border(0.5, t.border_strong)
                        .cursor(Cursor::Pointer)
                        .child(text("+").font(TextStyle::new(12.0, 700.0)).color(t.text))
                        .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                            tx.instant();
                            let cur = st.workspace.indicators.vrvp.row_count;
                            st.set_vrvp_rows((cur + 10).min(500));
                        }),
                )
                .child(
                    el()
                        .key("vrvp-rows-apply")
                        .h(24.0)
                        .px(8.0)
                        .center()
                        .radius(3.0)
                        .fill(t.accent_soft)
                        .hover_fill(t.elevated)
                        .border(0.5, t.accent)
                        .cursor(Cursor::Pointer)
                        .child(text("Set").font(TextStyle::new(10.0, 700.0)).color(t.accent))
                        .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                            tx.instant();
                            st.apply_vrvp_rows_input();
                        }),
                );

            let mut row_presets = row().gap(4.0).center_y();
            for n in [24usize, 48, 100, 120, 240] {
                let is_cur = vrvp.row_count == n;
                row_presets = row_presets.child(
                    el()
                        .key(format!("vrvp-rows-{n}"))
                        .h(22.0)
                        .px(7.0)
                        .center()
                        .radius(3.0)
                        .fill(if is_cur { t.accent_soft } else { Color::TRANSPARENT })
                        .hover_fill(t.surface_alt)
                        .border(0.5, if is_cur { t.accent } else { t.border })
                        .cursor(Cursor::Pointer)
                        .child(
                            text(n.to_string())
                                .font(TextStyle::new(10.0, if is_cur { 700.0 } else { 500.0 }).mono())
                                .color(if is_cur { t.accent } else { t.text_muted }),
                        )
                        .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                            tx.instant();
                            st.set_vrvp_rows(n);
                        }),
                );
            }

            let mut tick_presets = row().gap(4.0).center_y();
            for tk in [1usize, 5, 10, 25, 50, 100] {
                let is_cur = vrvp.ticks_per_row == tk;
                tick_presets = tick_presets.child(
                    el()
                        .key(format!("vrvp-ticks-{tk}"))
                        .h(22.0)
                        .px(7.0)
                        .center()
                        .radius(3.0)
                        .fill(if is_cur { t.accent_soft } else { Color::TRANSPARENT })
                        .hover_fill(t.surface_alt)
                        .border(0.5, if is_cur { t.accent } else { t.border })
                        .cursor(Cursor::Pointer)
                        .child(
                            text(tk.to_string())
                                .font(TextStyle::new(10.0, if is_cur { 700.0 } else { 500.0 }).mono())
                                .color(if is_cur { t.accent } else { t.text_muted }),
                        )
                        .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                            tx.instant();
                            st.workspace.indicators.vrvp.ticks_per_row = tk;
                            st.save_workspace();
                        }),
                );
            }

            fields = fields
                .child(form_row("Enabled", flat_check("vrvp-en", vrvp.enabled, |st| {
                    st.workspace.indicators.vrvp.enabled = !st.workspace.indicators.vrvp.enabled;
                    st.save_workspace();
                })))
                .child(el().w_full().h(1.0).fill(t.border.alpha(0.5)))
                .child(form_row(
                    "Rows Layout",
                    row()
                        .gap(4.0)
                        .child(seg_btn(
                            "vrvp-layout-rows".into(),
                            "Number of Rows",
                            vrvp.rows_layout == VrvpRowsLayout::NumberOfRows,
                            |st| {
                                st.workspace.indicators.vrvp.rows_layout = VrvpRowsLayout::NumberOfRows;
                                st.save_workspace();
                            },
                        ))
                        .child(seg_btn(
                            "vrvp-layout-ticks".into(),
                            "Ticks Per Row",
                            vrvp.rows_layout == VrvpRowsLayout::TicksPerRow,
                            |st| {
                                st.workspace.indicators.vrvp.rows_layout = VrvpRowsLayout::TicksPerRow;
                                st.save_workspace();
                            },
                        )),
                ));
            if vrvp.rows_layout == VrvpRowsLayout::TicksPerRow {
                fields = fields
                    .child(form_row("Ticks Per Row", tick_presets));
            } else {
                fields = fields
                    .child(form_row("Row Size (8–500)", row_ctrl))
                    .child(form_row("Row Presets", row_presets));
            }
            fields = fields
                .child(el().w_full().h(1.0).fill(t.border.alpha(0.5)))
                .child(form_row(
                    "Volume Display",
                    row()
                        .gap(4.0)
                        .child(seg_btn("vrvp-m-ud".into(), "Up/Down", vrvp.mode == VrvpDisplayMode::UpDown, |st| {
                            st.workspace.indicators.vrvp.mode = VrvpDisplayMode::UpDown;
                            st.save_workspace();
                        }))
                        .child(seg_btn("vrvp-m-tot".into(), "Total", vrvp.mode == VrvpDisplayMode::Total, |st| {
                            st.workspace.indicators.vrvp.mode = VrvpDisplayMode::Total;
                            st.save_workspace();
                        }))
                        .child(seg_btn("vrvp-m-del".into(), "Delta", vrvp.mode == VrvpDisplayMode::Delta, |st| {
                            st.workspace.indicators.vrvp.mode = VrvpDisplayMode::Delta;
                            st.save_workspace();
                        })),
                ))
                .child(form_row(
                    "Placement",
                    row()
                        .gap(4.0)
                        .child(seg_btn("vrvp-side-r".into(), "Right", vrvp.right_side, |st| {
                            st.workspace.indicators.vrvp.right_side = true;
                            st.save_workspace();
                        }))
                        .child(seg_btn("vrvp-side-l".into(), "Left", !vrvp.right_side, |st| {
                            st.workspace.indicators.vrvp.right_side = false;
                            st.save_workspace();
                        })),
                ))
                .child(form_row(
                    "Value Area %",
                    row()
                        .gap(4.0)
                        .child(seg_btn("vrvp-va-68".into(), "68%", (vrvp.value_area_pct - 68.0).abs() < 0.5, |st| {
                            st.workspace.indicators.vrvp.value_area_pct = 68.0;
                            st.save_workspace();
                        }))
                        .child(seg_btn("vrvp-va-70".into(), "70%", (vrvp.value_area_pct - 70.0).abs() < 0.5, |st| {
                            st.workspace.indicators.vrvp.value_area_pct = 70.0;
                            st.save_workspace();
                        }))
                        .child(seg_btn("vrvp-va-75".into(), "75%", (vrvp.value_area_pct - 75.0).abs() < 0.5, |st| {
                            st.workspace.indicators.vrvp.value_area_pct = 75.0;
                            st.save_workspace();
                        })),
                ))
                .child(form_row(
                    "Profile Width",
                    row()
                        .gap(4.0)
                        .child(seg_btn("vrvp-w-18".into(), "18%", (vrvp.width_pct - 18.0).abs() < 1.0, |st| {
                            st.workspace.indicators.vrvp.width_pct = 18.0;
                            st.save_workspace();
                        }))
                        .child(seg_btn("vrvp-w-24".into(), "24%", (vrvp.width_pct - 24.0).abs() < 1.0, |st| {
                            st.workspace.indicators.vrvp.width_pct = 24.0;
                            st.save_workspace();
                        }))
                        .child(seg_btn("vrvp-w-35".into(), "35%", (vrvp.width_pct - 35.0).abs() < 1.0, |st| {
                            st.workspace.indicators.vrvp.width_pct = 35.0;
                            st.save_workspace();
                        })),
                ))
                .child(form_row(
                    "Volume Source",
                    row()
                        .gap(4.0)
                        .child(seg_btn("vrvp-src-a".into(), "Auto", vrvp.volume_source == VrvpVolumeSource::Auto, |st| {
                            st.workspace.indicators.vrvp.volume_source = VrvpVolumeSource::Auto;
                            st.save_workspace();
                        }))
                        .child(seg_btn("vrvp-src-g".into(), "Global", vrvp.volume_source == VrvpVolumeSource::Global, |st| {
                            st.workspace.indicators.vrvp.volume_source = VrvpVolumeSource::Global;
                            st.save_workspace();
                        }))
                        .child(seg_btn("vrvp-src-n".into(), "Native", vrvp.volume_source == VrvpVolumeSource::Native, |st| {
                            st.workspace.indicators.vrvp.volume_source = VrvpVolumeSource::Native;
                            st.save_workspace();
                        })),
                ))
                .child(el().w_full().h(1.0).fill(t.border.alpha(0.5)))
                .child(form_row("Point of Control (POC)", flat_check("vrvp-poc", vrvp.show_poc, |st| {
                    st.workspace.indicators.vrvp.show_poc = !st.workspace.indicators.vrvp.show_poc;
                    st.save_workspace();
                })))
                .child(form_row("Value Area Lines (VAH / VAL)", flat_check("vrvp-valines", vrvp.show_value_area_lines, |st| {
                    st.workspace.indicators.vrvp.show_value_area_lines = !st.workspace.indicators.vrvp.show_value_area_lines;
                    st.save_workspace();
                })))
                .child(form_row("POC Axis Label", flat_check("vrvp-lbls", vrvp.show_labels, |st| {
                    st.workspace.indicators.vrvp.show_labels = !st.workspace.indicators.vrvp.show_labels;
                    st.save_workspace();
                })));
        }
        "ema" => {
            let ema_palette = ["#EF4444", "#FFFFFF", "#C084FC", "#F59E0B", "#26A69A", "#38BDF8"];
            for (idx, ema) in ind.emas.iter().enumerate() {
                let col_dot = hex_color(&ema.color, Color::WHITE);
                let cur_col = ema.color.clone();
                let mut swatches = row().gap(3.0).center_y();
                for hex in ema_palette {
                    let sel = cur_col.eq_ignore_ascii_case(hex);
                    let h = hex.to_string();
                    swatches = swatches.child(
                        el()
                            .size(14.0, 14.0)
                            .center()
                            .radius(7.0)
                            .border(if sel { 1.5 } else { 0.0 }, t.text)
                            .cursor(Cursor::Pointer)
                            .child(el().size(9.0, 9.0).radius(4.5).fill(c(hex)).border(0.5, t.border_strong))
                            .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                                tx.instant();
                                if let Some(e) = st.workspace.indicators.emas.get_mut(idx) {
                                    e.color = h.clone();
                                }
                                st.recompute_all_indicators();
                            }),
                    );
                }
                fields = fields.child(
                    row()
                        .key(format!("ema-cfg-{}", ema.id))
                        .w_full()
                        .h(34.0)
                        .px(14.0)
                        .gap(6.0)
                        .center_y()
                        .child(el().size(9.0, 9.0).radius(4.5).fill(col_dot))
                        .child(
                            el()
                                .size(20.0, 20.0)
                                .center()
                                .radius(3.0)
                                .fill(t.bg)
                                .hover_fill(t.surface_alt)
                                .border(0.5, t.border_strong)
                                .cursor(Cursor::Pointer)
                                .child(text("−").font(TextStyle::new(11.0, 700.0)).color(t.text))
                                .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                                    tx.instant();
                                    if let Some(e) = st.workspace.indicators.emas.get_mut(idx) {
                                        e.period = e.period.saturating_sub(1).max(2);
                                    }
                                    st.recompute_all_indicators();
                                }),
                        )
                        .child(
                            text(format!("EMA {}", ema.period))
                                .w(64.0)
                                .align(Align::Center)
                                .font(TextStyle::new(11.5, 600.0).mono())
                                .color(t.text),
                        )
                        .child(
                            el()
                                .size(20.0, 20.0)
                                .center()
                                .radius(3.0)
                                .fill(t.bg)
                                .hover_fill(t.surface_alt)
                                .border(0.5, t.border_strong)
                                .cursor(Cursor::Pointer)
                                .child(text("+").font(TextStyle::new(11.0, 700.0)).color(t.text))
                                .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                                    tx.instant();
                                    if let Some(e) = st.workspace.indicators.emas.get_mut(idx) {
                                        e.period = (e.period + 1).min(500);
                                    }
                                    st.recompute_all_indicators();
                                }),
                        )
                        .child(spacer())
                        .child(swatches)
                        .child(
                            el()
                                .h(22.0)
                                .px(7.0)
                                .center()
                                .radius(3.0)
                                .fill(if ema.visible { t.accent_soft } else { Color::TRANSPARENT })
                                .border(0.5, if ema.visible { t.accent } else { t.border })
                                .cursor(Cursor::Pointer)
                                .child(
                                    text(if ema.visible { "On" } else { "Off" })
                                        .font(TextStyle::new(10.0, 600.0).mono())
                                        .color(if ema.visible { t.accent } else { t.text_dim }),
                                )
                                .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                                    tx.instant();
                                    if let Some(e) = st.workspace.indicators.emas.get_mut(idx) {
                                        e.visible = !e.visible;
                                    }
                                    st.recompute_all_indicators();
                                }),
                        )
                        .child(
                            el()
                                .size(22.0, 22.0)
                                .center()
                                .radius(3.0)
                                .hover_fill(t.bear.alpha(0.18))
                                .cursor(Cursor::Pointer)
                                .child(text("✕").font(TextStyle::new(10.0, 700.0)).color(t.bear))
                                .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                                    tx.instant();
                                    if idx < st.workspace.indicators.emas.len() {
                                        st.workspace.indicators.emas.remove(idx);
                                        st.recompute_all_indicators();
                                    }
                                }),
                        ),
                );
            }
            fields = fields
                .child(el().w_full().h(1.0).my(4.0).fill(t.border))
                .child(form_row(
                    "Presets",
                    row()
                        .gap(4.0)
                        .child(preset_btn("50 / 200", t, |st| {
                            st.workspace.indicators.emas = vec![
                                EmaConfig { id: "ema-50".into(), period: 50, color: "#EF4444".into(), line_width: 2.0, source: PriceSource::Close, visible: true },
                                EmaConfig { id: "ema-200".into(), period: 200, color: "#FFFFFF".into(), line_width: 2.0, source: PriceSource::Close, visible: true },
                            ];
                            st.recompute_all_indicators();
                        }))
                        .child(preset_btn("20/50/100/200", t, |st| {
                            st.workspace.indicators.emas = vec![
                                EmaConfig { id: "ema-20".into(), period: 20, color: "#C084FC".into(), line_width: 1.6, source: PriceSource::Close, visible: true },
                                EmaConfig { id: "ema-50".into(), period: 50, color: "#EF4444".into(), line_width: 2.0, source: PriceSource::Close, visible: true },
                                EmaConfig { id: "ema-100".into(), period: 100, color: "#F59E0B".into(), line_width: 1.8, source: PriceSource::Close, visible: true },
                                EmaConfig { id: "ema-200".into(), period: 200, color: "#FFFFFF".into(), line_width: 2.0, source: PriceSource::Close, visible: true },
                            ];
                            st.recompute_all_indicators();
                        }))
                        .child(preset_btn("9/21/55/200", t, |st| {
                            st.workspace.indicators.emas = vec![
                                EmaConfig { id: "ema-9".into(), period: 9, color: "#22D3EE".into(), line_width: 1.4, source: PriceSource::Close, visible: true },
                                EmaConfig { id: "ema-21".into(), period: 21, color: "#F59E0B".into(), line_width: 1.6, source: PriceSource::Close, visible: true },
                                EmaConfig { id: "ema-55".into(), period: 55, color: "#EF4444".into(), line_width: 1.8, source: PriceSource::Close, visible: true },
                                EmaConfig { id: "ema-200".into(), period: 200, color: "#FFFFFF".into(), line_width: 2.0, source: PriceSource::Close, visible: true },
                            ];
                            st.recompute_all_indicators();
                        })),
                ))
                .child(form_row(
                    "Add Period",
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text_input(&s.ema_period_input, TextStyle::new(11.0, 600.0).mono())
                                .single_line()
                                .w(54.0)
                                .h(24.0)
                                .px(6.0)
                                .align_y(Align::Center)
                                .radius(3.0)
                                .fill(t.bg)
                                .border(1.0, t.border_strong)
                                .color(t.text)
                                .on_edit(|st: &mut AppState| &mut st.ema_period_input),
                        )
                        .child(preset_btn("+ Add", t, |st| {
                            if let Ok(p) = st.ema_period_input.text.trim().parse::<usize>()
                                && (2..=500).contains(&p)
                            {
                                let palette = ["#C084FC", "#F59E0B", "#34D399", "#FB7185", "#A78BFA"];
                                let col = palette[st.workspace.indicators.emas.len() % palette.len()];
                                st.workspace.indicators.emas.push(EmaConfig {
                                    id: format!("ema-{p}-{}", chrono::Utc::now().timestamp()),
                                    period: p,
                                    color: col.into(),
                                    line_width: 1.8,
                                    source: PriceSource::Close,
                                    visible: true,
                                });
                                st.recompute_all_indicators();
                            }
                        })),
                ))
                .child(form_row("Price Axis Labels", flat_check("ema-axis-lbl", ind.show_ema_axis_labels, |st| {
                    st.workspace.indicators.show_ema_axis_labels = !st.workspace.indicators.show_ema_axis_labels;
                    st.save_workspace();
                })));
        }
        "sma" => {
            fields = fields
                .child(form_row(
                    "Presets",
                    row()
                        .gap(6.0)
                        .child(preset_btn("SMA 20/50/200", t, |st| {
                            st.workspace.indicators.smas = vec![
                                SmaConfig { id: "sma-20".into(), period: 20, color: "#FACC15".into(), line_width: 1.4, source: PriceSource::Close, visible: true },
                                SmaConfig { id: "sma-50".into(), period: 50, color: "#34D399".into(), line_width: 1.6, source: PriceSource::Close, visible: true },
                                SmaConfig { id: "sma-200".into(), period: 200, color: "#A78BFA".into(), line_width: 1.8, source: PriceSource::Close, visible: true },
                            ];
                            st.recompute_all_indicators();
                        }))
                        .child(preset_btn("Clear All", t, |st| {
                            st.workspace.indicators.smas.clear();
                            st.recompute_all_indicators();
                        })),
                ))
                .child(form_row(
                    "Add Period",
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text_input(&s.sma_period_input, TextStyle::new(11.0, 600.0).mono())
                                .single_line()
                                .w(54.0)
                                .h(24.0)
                                .px(6.0)
                                .align_y(Align::Center)
                                .radius(3.0)
                                .fill(t.bg)
                                .border(1.0, t.border_strong)
                                .color(t.text)
                                .on_edit(|st: &mut AppState| &mut st.sma_period_input),
                        )
                        .child(preset_btn("+ Add", t, |st| {
                            if let Ok(p) = st.sma_period_input.text.trim().parse::<usize>()
                                && (2..=500).contains(&p)
                            {
                                let palette = ["#FACC15", "#34D399", "#38BDF8", "#FB7185"];
                                let col = palette[st.workspace.indicators.smas.len() % palette.len()];
                                st.workspace.indicators.smas.push(SmaConfig {
                                    id: format!("sma-{p}-{}", chrono::Utc::now().timestamp()),
                                    period: p,
                                    color: col.into(),
                                    line_width: 1.6,
                                    source: PriceSource::Close,
                                    visible: true,
                                });
                                st.recompute_all_indicators();
                            }
                        })),
                ));
        }
        "vmc" => {
            let vmc = &ind.vmc;
            fields = fields
                .child(form_row(
                    "Preset",
                    row()
                        .gap(4.0)
                        .child(preset_btn("TradingView Full", t, |st| {
                            let v = &mut st.workspace.indicators.vmc;
                            v.enabled = true;
                            v.show_wt = true;
                            v.show_vwap = true;
                            v.show_mfi = true;
                            v.show_mfi_bar = true;
                            v.show_rsi = true;
                            v.show_stoch = true;
                            v.show_wt_divs = true;
                            v.show_wt_add_divs = true;
                            v.show_rsi_divs = true;
                            v.show_gold_buy = true;
                            st.recompute_all_indicators();
                        }))
                        .child(preset_btn("Cipher Simple", t, |st| {
                            let v = &mut st.workspace.indicators.vmc;
                            v.enabled = true;
                            v.show_wt = true;
                            v.show_vwap = true;
                            v.show_mfi = true;
                            v.show_mfi_bar = true;
                            v.show_rsi = false;
                            v.show_stoch = false;
                            v.show_wt_divs = true;
                            v.show_wt_add_divs = false;
                            v.show_wt_hidden_divs = false;
                            v.show_rsi_divs = false;
                            v.show_gold_buy = true;
                            st.recompute_all_indicators();
                        })),
                ))
                .child(el().w_full().h(1.0).fill(t.border.alpha(0.5)))
                .child(form_row("WT Channel Length", int_stepper(
                    "vmc-ch",
                    vmc.wt_channel_len.to_string(),
                    |st| st.workspace.indicators.vmc.wt_channel_len = st.workspace.indicators.vmc.wt_channel_len.saturating_sub(1).max(2),
                    |st| st.workspace.indicators.vmc.wt_channel_len = (st.workspace.indicators.vmc.wt_channel_len + 1).min(50),
                )))
                .child(form_row("WT Average Length", int_stepper(
                    "vmc-avg",
                    vmc.wt_average_len.to_string(),
                    |st| st.workspace.indicators.vmc.wt_average_len = st.workspace.indicators.vmc.wt_average_len.saturating_sub(1).max(2),
                    |st| st.workspace.indicators.vmc.wt_average_len = (st.workspace.indicators.vmc.wt_average_len + 1).min(50),
                )))
                .child(form_row("WT MA Length", int_stepper(
                    "vmc-ma",
                    vmc.wt_ma_len.to_string(),
                    |st| st.workspace.indicators.vmc.wt_ma_len = st.workspace.indicators.vmc.wt_ma_len.saturating_sub(1).max(1),
                    |st| st.workspace.indicators.vmc.wt_ma_len = (st.workspace.indicators.vmc.wt_ma_len + 1).min(20),
                )))
                .child(el().w_full().h(1.0).fill(t.border.alpha(0.5)))
                .child(form_row("WaveTrend Waves", flat_check("vmc-wt", vmc.show_wt, |st| {
                    st.workspace.indicators.vmc.show_wt = !st.workspace.indicators.vmc.show_wt;
                    st.save_workspace();
                })))
                .child(form_row("VWAP Wave", flat_check("vmc-vwap", vmc.show_vwap, |st| {
                    st.workspace.indicators.vmc.show_vwap = !st.workspace.indicators.vmc.show_vwap;
                    st.save_workspace();
                })))
                .child(form_row("RSI + MFI Money Flow", flat_check("vmc-mfi", vmc.show_mfi, |st| {
                    st.workspace.indicators.vmc.show_mfi = !st.workspace.indicators.vmc.show_mfi;
                    st.save_workspace();
                })))
                .child(form_row("Bottom MFI Ribbon", flat_check("vmc-mfibar", vmc.show_mfi_bar, |st| {
                    st.workspace.indicators.vmc.show_mfi_bar = !st.workspace.indicators.vmc.show_mfi_bar;
                    st.save_workspace();
                })))
                .child(form_row("Wilder RSI (14)", flat_check("vmc-rsi", vmc.show_rsi, |st| {
                    st.workspace.indicators.vmc.show_rsi = !st.workspace.indicators.vmc.show_rsi;
                    st.save_workspace();
                })))
                .child(form_row("Stochastic RSI", flat_check("vmc-stoch", vmc.show_stoch, |st| {
                    st.workspace.indicators.vmc.show_stoch = !st.workspace.indicators.vmc.show_stoch;
                    st.save_workspace();
                })))
                .child(form_row("Primary Divergences", flat_check("vmc-div1", vmc.show_wt_divs, |st| {
                    st.workspace.indicators.vmc.show_wt_divs = !st.workspace.indicators.vmc.show_wt_divs;
                    st.recompute_all_indicators();
                })))
                .child(form_row("Secondary Divergences", flat_check("vmc-div2", vmc.show_wt_add_divs, |st| {
                    st.workspace.indicators.vmc.show_wt_add_divs = !st.workspace.indicators.vmc.show_wt_add_divs;
                    st.recompute_all_indicators();
                })))
                .child(form_row("Hidden Divergences", flat_check("vmc-divh", vmc.show_wt_hidden_divs, |st| {
                    st.workspace.indicators.vmc.show_wt_hidden_divs = !st.workspace.indicators.vmc.show_wt_hidden_divs;
                    st.recompute_all_indicators();
                })))
                .child(form_row("Mirror Divs on Price", flat_check("vmc-pdiv", vmc.show_price_divs, |st| {
                    st.workspace.indicators.vmc.show_price_divs = !st.workspace.indicators.vmc.show_price_divs;
                    st.save_workspace();
                })))
                .child(form_row("Gold Buy Signals", flat_check("vmc-gold", vmc.show_gold_buy, |st| {
                    st.workspace.indicators.vmc.show_gold_buy = !st.workspace.indicators.vmc.show_gold_buy;
                    st.recompute_all_indicators();
                })));
        }
        "vwap" => {
            fields = fields
                .child(form_row("Session VWAP", flat_check("vwap-en", ind.vwap.enabled, |st| {
                    st.workspace.indicators.vwap.enabled = !st.workspace.indicators.vwap.enabled;
                    st.recompute_all_indicators();
                })))
                .child(form_row("±1σ / ±2σ Std Dev Bands", flat_check("vwap-bands", ind.vwap.show_bands, |st| {
                    st.workspace.indicators.vwap.show_bands = !st.workspace.indicators.vwap.show_bands;
                    st.save_workspace();
                })))
                .child(form_row("Line Color", color_picker("vwap", &ind.vwap.color, |st, hex| {
                    st.workspace.indicators.vwap.color = hex;
                })));
        }
        "bollinger" => {
            let bb = &ind.bollinger;
            fields = fields
                .child(form_row("Enabled", flat_check("bb-en", bb.enabled, |st| {
                    st.workspace.indicators.bollinger.enabled = !st.workspace.indicators.bollinger.enabled;
                    st.recompute_all_indicators();
                })))
                .child(form_row("Length", int_stepper(
                    "bb-len",
                    bb.period.to_string(),
                    |st| st.workspace.indicators.bollinger.period = st.workspace.indicators.bollinger.period.saturating_sub(1).max(2),
                    |st| st.workspace.indicators.bollinger.period = (st.workspace.indicators.bollinger.period + 1).min(200),
                )))
                .child(form_row("StdDev Multiplier", int_stepper(
                    "bb-mult",
                    format!("{:.1}", bb.mult),
                    |st| st.workspace.indicators.bollinger.mult = (st.workspace.indicators.bollinger.mult - 0.5).max(0.5),
                    |st| st.workspace.indicators.bollinger.mult = (st.workspace.indicators.bollinger.mult + 0.5).min(5.0),
                )))
                .child(form_row("Band Color", color_picker("bb", &bb.color, |st, hex| {
                    st.workspace.indicators.bollinger.color = hex;
                })));
        }
        "supertrend" => {
            let st_c = &ind.supertrend;
            fields = fields
                .child(form_row("Enabled", flat_check("st-en", st_c.enabled, |st| {
                    st.workspace.indicators.supertrend.enabled = !st.workspace.indicators.supertrend.enabled;
                    st.recompute_all_indicators();
                })))
                .child(form_row("ATR Length", int_stepper(
                    "st-len",
                    st_c.atr_period.to_string(),
                    |st| st.workspace.indicators.supertrend.atr_period = st.workspace.indicators.supertrend.atr_period.saturating_sub(1).max(2),
                    |st| st.workspace.indicators.supertrend.atr_period = (st.workspace.indicators.supertrend.atr_period + 1).min(100),
                )))
                .child(form_row("Factor", int_stepper(
                    "st-fac",
                    format!("{:.1}", st_c.factor),
                    |st| st.workspace.indicators.supertrend.factor = (st.workspace.indicators.supertrend.factor - 0.5).max(0.5),
                    |st| st.workspace.indicators.supertrend.factor = (st.workspace.indicators.supertrend.factor + 0.5).min(8.0),
                )));
        }
        "ichimoku" => {
            let ic = &ind.ichimoku;
            fields = fields
                .child(form_row("Enabled", flat_check("ic-en", ic.enabled, |st| {
                    st.workspace.indicators.ichimoku.enabled = !st.workspace.indicators.ichimoku.enabled;
                    st.recompute_all_indicators();
                })))
                .child(form_row("Conversion Line (Tenkan)", int_stepper(
                    "ic-conv",
                    ic.conversion_len.to_string(),
                    |st| st.workspace.indicators.ichimoku.conversion_len = st.workspace.indicators.ichimoku.conversion_len.saturating_sub(1).max(2),
                    |st| st.workspace.indicators.ichimoku.conversion_len = (st.workspace.indicators.ichimoku.conversion_len + 1).min(100),
                )))
                .child(form_row("Base Line (Kijun)", int_stepper(
                    "ic-base",
                    ic.base_len.to_string(),
                    |st| st.workspace.indicators.ichimoku.base_len = st.workspace.indicators.ichimoku.base_len.saturating_sub(1).max(5),
                    |st| st.workspace.indicators.ichimoku.base_len = (st.workspace.indicators.ichimoku.base_len + 1).min(150),
                )))
                .child(form_row("Leading Span B", int_stepper(
                    "ic-spanb",
                    ic.span_b_len.to_string(),
                    |st| st.workspace.indicators.ichimoku.span_b_len = st.workspace.indicators.ichimoku.span_b_len.saturating_sub(2).max(10),
                    |st| st.workspace.indicators.ichimoku.span_b_len = (st.workspace.indicators.ichimoku.span_b_len + 2).min(200),
                )))
                .child(form_row("Lagging / Displacement", int_stepper(
                    "ic-disp",
                    ic.displacement.to_string(),
                    |st| st.workspace.indicators.ichimoku.displacement = st.workspace.indicators.ichimoku.displacement.saturating_sub(1).max(1),
                    |st| st.workspace.indicators.ichimoku.displacement = (st.workspace.indicators.ichimoku.displacement + 1).min(100),
                )));
        }
        "psar" => {
            let ps = &ind.psar;
            fields = fields
                .child(form_row("Enabled", flat_check("ps-en", ps.enabled, |st| {
                    st.workspace.indicators.psar.enabled = !st.workspace.indicators.psar.enabled;
                    st.recompute_all_indicators();
                })))
                .child(form_row("Start", int_stepper(
                    "ps-start",
                    format!("{:.2}", ps.start),
                    |st| st.workspace.indicators.psar.start = (st.workspace.indicators.psar.start - 0.01).max(0.01),
                    |st| st.workspace.indicators.psar.start = (st.workspace.indicators.psar.start + 0.01).min(0.20),
                )))
                .child(form_row("Increment", int_stepper(
                    "ps-inc",
                    format!("{:.2}", ps.increment),
                    |st| st.workspace.indicators.psar.increment = (st.workspace.indicators.psar.increment - 0.01).max(0.01),
                    |st| st.workspace.indicators.psar.increment = (st.workspace.indicators.psar.increment + 0.01).min(0.20),
                )))
                .child(form_row("Max Value", int_stepper(
                    "ps-max",
                    format!("{:.2}", ps.maximum),
                    |st| st.workspace.indicators.psar.maximum = (st.workspace.indicators.psar.maximum - 0.05).max(0.05),
                    |st| st.workspace.indicators.psar.maximum = (st.workspace.indicators.psar.maximum + 0.05).min(0.50),
                )));
        }
        "keltner" => {
            let kc = &ind.keltner;
            fields = fields
                .child(form_row("Enabled", flat_check("kc-en", kc.enabled, |st| {
                    st.workspace.indicators.keltner.enabled = !st.workspace.indicators.keltner.enabled;
                    st.recompute_all_indicators();
                })))
                .child(form_row("EMA Length", int_stepper(
                    "kc-ema",
                    kc.ema_period.to_string(),
                    |st| st.workspace.indicators.keltner.ema_period = st.workspace.indicators.keltner.ema_period.saturating_sub(1).max(2),
                    |st| st.workspace.indicators.keltner.ema_period = (st.workspace.indicators.keltner.ema_period + 1).min(200),
                )))
                .child(form_row("ATR Length", int_stepper(
                    "kc-atr",
                    kc.atr_period.to_string(),
                    |st| st.workspace.indicators.keltner.atr_period = st.workspace.indicators.keltner.atr_period.saturating_sub(1).max(2),
                    |st| st.workspace.indicators.keltner.atr_period = (st.workspace.indicators.keltner.atr_period + 1).min(100),
                )))
                .child(form_row("Multiplier", int_stepper(
                    "kc-mult",
                    format!("{:.1}", kc.mult),
                    |st| st.workspace.indicators.keltner.mult = (st.workspace.indicators.keltner.mult - 0.5).max(0.5),
                    |st| st.workspace.indicators.keltner.mult = (st.workspace.indicators.keltner.mult + 0.5).min(5.0),
                )))
                .child(form_row("Channel Color", color_picker("kc", &kc.color, |st, hex| {
                    st.workspace.indicators.keltner.color = hex;
                })));
        }
        "rsi" => {
            let r = &ind.rsi_pane;
            fields = fields
                .child(form_row("Enabled", flat_check("rsi-en", r.enabled, |st| {
                    st.workspace.indicators.rsi_pane.enabled = !st.workspace.indicators.rsi_pane.enabled;
                    st.recompute_all_indicators();
                })))
                .child(form_row("RSI Length", int_stepper(
                    "rsi-len",
                    r.period.to_string(),
                    |st| st.workspace.indicators.rsi_pane.period = st.workspace.indicators.rsi_pane.period.saturating_sub(1).max(2),
                    |st| st.workspace.indicators.rsi_pane.period = (st.workspace.indicators.rsi_pane.period + 1).min(100),
                )))
                .child(form_row("MA Length", int_stepper(
                    "rsi-ma",
                    r.ma_period.to_string(),
                    |st| st.workspace.indicators.rsi_pane.ma_period = st.workspace.indicators.rsi_pane.ma_period.saturating_sub(1).max(2),
                    |st| st.workspace.indicators.rsi_pane.ma_period = (st.workspace.indicators.rsi_pane.ma_period + 1).min(100),
                )));
        }
        "macd" => {
            let m = &ind.macd;
            fields = fields
                .child(form_row("Enabled", flat_check("macd-en", m.enabled, |st| {
                    st.workspace.indicators.macd.enabled = !st.workspace.indicators.macd.enabled;
                    st.recompute_all_indicators();
                })))
                .child(form_row("Fast Length", int_stepper(
                    "macd-fast",
                    m.fast_len.to_string(),
                    |st| st.workspace.indicators.macd.fast_len = st.workspace.indicators.macd.fast_len.saturating_sub(1).max(2),
                    |st| st.workspace.indicators.macd.fast_len = (st.workspace.indicators.macd.fast_len + 1).min(100),
                )))
                .child(form_row("Slow Length", int_stepper(
                    "macd-slow",
                    m.slow_len.to_string(),
                    |st| st.workspace.indicators.macd.slow_len = st.workspace.indicators.macd.slow_len.saturating_sub(1).max(5),
                    |st| st.workspace.indicators.macd.slow_len = (st.workspace.indicators.macd.slow_len + 1).min(200),
                )))
                .child(form_row("Signal Smoothing", int_stepper(
                    "macd-sig",
                    m.signal_len.to_string(),
                    |st| st.workspace.indicators.macd.signal_len = st.workspace.indicators.macd.signal_len.saturating_sub(1).max(2),
                    |st| st.workspace.indicators.macd.signal_len = (st.workspace.indicators.macd.signal_len + 1).min(50),
                )));
        }
        "stochrsi" => {
            let sr = &ind.stoch_rsi_pane;
            fields = fields
                .child(form_row("Enabled", flat_check("sr-en", sr.enabled, |st| {
                    st.workspace.indicators.stoch_rsi_pane.enabled = !st.workspace.indicators.stoch_rsi_pane.enabled;
                    st.recompute_all_indicators();
                })))
                .child(form_row("RSI Length", int_stepper(
                    "sr-rsi",
                    sr.rsi_len.to_string(),
                    |st| st.workspace.indicators.stoch_rsi_pane.rsi_len = st.workspace.indicators.stoch_rsi_pane.rsi_len.saturating_sub(1).max(2),
                    |st| st.workspace.indicators.stoch_rsi_pane.rsi_len = (st.workspace.indicators.stoch_rsi_pane.rsi_len + 1).min(100),
                )))
                .child(form_row("Stochastic Length", int_stepper(
                    "sr-sto",
                    sr.stoch_len.to_string(),
                    |st| st.workspace.indicators.stoch_rsi_pane.stoch_len = st.workspace.indicators.stoch_rsi_pane.stoch_len.saturating_sub(1).max(2),
                    |st| st.workspace.indicators.stoch_rsi_pane.stoch_len = (st.workspace.indicators.stoch_rsi_pane.stoch_len + 1).min(100),
                )))
                .child(form_row("Smooth K", int_stepper(
                    "sr-k",
                    sr.smooth_k.to_string(),
                    |st| st.workspace.indicators.stoch_rsi_pane.smooth_k = st.workspace.indicators.stoch_rsi_pane.smooth_k.saturating_sub(1).max(1),
                    |st| st.workspace.indicators.stoch_rsi_pane.smooth_k = (st.workspace.indicators.stoch_rsi_pane.smooth_k + 1).min(20),
                )))
                .child(form_row("Smooth D", int_stepper(
                    "sr-d",
                    sr.smooth_d.to_string(),
                    |st| st.workspace.indicators.stoch_rsi_pane.smooth_d = st.workspace.indicators.stoch_rsi_pane.smooth_d.saturating_sub(1).max(1),
                    |st| st.workspace.indicators.stoch_rsi_pane.smooth_d = (st.workspace.indicators.stoch_rsi_pane.smooth_d + 1).min(20),
                )));
        }
        "squeeze" => {
            let sq = &ind.squeeze;
            fields = fields
                .child(form_row("Enabled", flat_check("sq-en", sq.enabled, |st| {
                    st.workspace.indicators.squeeze.enabled = !st.workspace.indicators.squeeze.enabled;
                    st.recompute_all_indicators();
                })))
                .child(form_row("BB Length", int_stepper(
                    "sq-bbl",
                    sq.bb_len.to_string(),
                    |st| st.workspace.indicators.squeeze.bb_len = st.workspace.indicators.squeeze.bb_len.saturating_sub(1).max(5),
                    |st| st.workspace.indicators.squeeze.bb_len = (st.workspace.indicators.squeeze.bb_len + 1).min(100),
                )))
                .child(form_row("BB Mult", int_stepper(
                    "sq-bbm",
                    format!("{:.1}", sq.bb_mult),
                    |st| st.workspace.indicators.squeeze.bb_mult = (st.workspace.indicators.squeeze.bb_mult - 0.5).max(0.5),
                    |st| st.workspace.indicators.squeeze.bb_mult = (st.workspace.indicators.squeeze.bb_mult + 0.5).min(4.0),
                )))
                .child(form_row("KC Length", int_stepper(
                    "sq-kcl",
                    sq.kc_len.to_string(),
                    |st| st.workspace.indicators.squeeze.kc_len = st.workspace.indicators.squeeze.kc_len.saturating_sub(1).max(5),
                    |st| st.workspace.indicators.squeeze.kc_len = (st.workspace.indicators.squeeze.kc_len + 1).min(100),
                )))
                .child(form_row("KC Mult", int_stepper(
                    "sq-kcm",
                    format!("{:.1}", sq.kc_mult),
                    |st| st.workspace.indicators.squeeze.kc_mult = (st.workspace.indicators.squeeze.kc_mult - 0.5).max(0.5),
                    |st| st.workspace.indicators.squeeze.kc_mult = (st.workspace.indicators.squeeze.kc_mult + 0.5).min(4.0),
                )));
        }
        "atr" => {
            fields = fields
                .child(form_row("Enabled", flat_check("atr-en", ind.atr.enabled, |st| {
                    st.workspace.indicators.atr.enabled = !st.workspace.indicators.atr.enabled;
                    st.recompute_all_indicators();
                })))
                .child(form_row("ATR Period", int_stepper(
                    "atr-len",
                    ind.atr.period.to_string(),
                    |st| st.workspace.indicators.atr.period = st.workspace.indicators.atr.period.saturating_sub(1).max(2),
                    |st| st.workspace.indicators.atr.period = (st.workspace.indicators.atr.period + 1).min(100),
                )));
        }
        "adx" => {
            fields = fields
                .child(form_row("Enabled", flat_check("adx-en", ind.adx.enabled, |st| {
                    st.workspace.indicators.adx.enabled = !st.workspace.indicators.adx.enabled;
                    st.recompute_all_indicators();
                })))
                .child(form_row("DI Length", int_stepper(
                    "adx-len",
                    ind.adx.period.to_string(),
                    |st| st.workspace.indicators.adx.period = st.workspace.indicators.adx.period.saturating_sub(1).max(2),
                    |st| st.workspace.indicators.adx.period = (st.workspace.indicators.adx.period + 1).min(100),
                )))
                .child(form_row("ADX Smoothing", int_stepper(
                    "adx-sm",
                    ind.adx.smoothing.to_string(),
                    |st| st.workspace.indicators.adx.smoothing = st.workspace.indicators.adx.smoothing.saturating_sub(1).max(2),
                    |st| st.workspace.indicators.adx.smoothing = (st.workspace.indicators.adx.smoothing + 1).min(100),
                )));
        }
        "cvd" => {
            fields = fields.child(form_row("Enabled", flat_check("cvd-en", ind.cvd.enabled, |st| {
                st.workspace.indicators.cvd.enabled = !st.workspace.indicators.cvd.enabled;
                st.recompute_all_indicators();
            })));
        }
        _ => {
            let mut grid_mode_row = row().gap(4.0).center_y();
            for (gm, lbl) in [
                (GridMode::Both, "Both"),
                (GridMode::Horizontal, "Horiz"),
                (GridMode::Vertical, "Vert"),
                (GridMode::Off, "Off"),
            ] {
                let cur = ind.grid_mode == gm;
                grid_mode_row = grid_mode_row.child(
                    el()
                        .key(format!("gm-{lbl}"))
                        .h(22.0)
                        .px(8.0)
                        .center()
                        .radius(3.0)
                        .fill(if cur { t.accent_soft } else { t.surface_alt })
                        .hover_fill(t.elevated)
                        .cursor(Cursor::Pointer)
                        .child(
                            text(lbl)
                                .font(TextStyle::new(10.0, if cur { 700.0 } else { 500.0 }))
                                .color(if cur { t.accent } else { t.text_muted }),
                        )
                        .on_press(move |st: &mut AppState| {
                            st.workspace.indicators.grid_mode = gm;
                            st.save_workspace();
                        }),
                );
            }
            fields = fields
                .child(form_row("Chart Grid Lines", grid_mode_row))
                .child(form_row(
                    "Grid Opacity",
                    int_stepper(
                        "grid-op",
                        format!("{}%", (ind.grid_opacity * 100.0).round() as i32),
                        |st| {
                            st.workspace.indicators.grid_opacity =
                                (st.workspace.indicators.grid_opacity - 0.15).max(0.15);
                            st.save_workspace();
                        },
                        |st| {
                            st.workspace.indicators.grid_opacity =
                                (st.workspace.indicators.grid_opacity + 0.15).min(1.50);
                            st.save_workspace();
                        },
                    ),
                ))
                .child(form_row("Volume Bars", flat_check("disp-vol", ind.show_volume_bars, |st| {
                    st.workspace.indicators.show_volume_bars = !st.workspace.indicators.show_volume_bars;
                    st.save_workspace();
                })))
                .child(form_row("Candle Countdown Timer", flat_check("disp-cd", ind.show_countdown, |st| {
                    st.workspace.indicators.show_countdown = !st.workspace.indicators.show_countdown;
                    st.save_workspace();
                })))
                .child(form_row("EMA Price Axis Tags", flat_check("disp-ema-lbl", ind.show_ema_axis_labels, |st| {
                    st.workspace.indicators.show_ema_axis_labels = !st.workspace.indicators.show_ema_axis_labels;
                    st.save_workspace();
                })))
                .child(form_row("Spot Index Reference Line", flat_check("disp-idx", ind.show_index_line, |st| {
                    st.workspace.indicators.show_index_line = !st.workspace.indicators.show_index_line;
                    st.save_workspace();
                })));
        }
    }

    let ind_alarm_kind = match cfg_id {
        "ema" => Some(AlertIndicatorKind::EmaPrice),
        "vrvp" => Some(AlertIndicatorKind::Vrvp),
        "vmc" => Some(AlertIndicatorKind::VmcSignal),
        "rsi" => Some(AlertIndicatorKind::RsiThreshold),
        "supertrend" => Some(AlertIndicatorKind::SupertrendFlip),
        _ => None,
    };

    let mut hdr = row()
        .w_full()
        .h(34.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .child(
            el()
                .key("ind-cfg-back")
                .h(22.0)
                .px(7.0)
                .center()
                .radius(3.0)
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(text("← Back").font(TextStyle::new(11.0, 600.0)).color(t.accent))
                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.indicator_settings_id = None;
                }),
        )
        .child(
            text(title)
                .font(TextStyle::new(12.0, 600.0))
                .color(t.text)
                .grow(1.0),
        );

    if let Some(ak) = ind_alarm_kind {
        hdr = hdr.child(
            el()
                .key("ind-cfg-add-alarm")
                .h(24.0)
                .px(8.0)
                .center()
                .radius(4.0)
                .fill(t.surface_alt)
                .hover_fill(t.elevated)
                .border(0.5, t.border_strong)
                .cursor(Cursor::Pointer)
                .child(
                    row()
                        .gap(5.0)
                        .center_y()
                        .child(icon_bell(t.accent, false))
                        .child(text("+ Alarm").font(TextStyle::new(10.5, 600.0)).color(t.accent)),
                )
                .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    st.open_indicator_alarm(ak);
                }),
        );
    }

    col()
        .grow(1.0)
        .shrink()
        .h_full()
        .min_h(0.0)
        .child(hdr)
        .child(el().w_full().h(1.0).fill(t.border))
        .child(fields)
}

/// Full TradingView-grade Alarms Modal: Price, Any Drawing Line/Shape, and Indicators + Active Manager + Trigger Log.
fn alerts_modal(s: &AppState) -> El {
    let t = &s.theme;
    let tile = s.active_tile();
    let market = s.market_for_key(&tile.market_key);
    let active_rt = s.runtimes.get(&tile.id);
    let now_sec = chrono::Utc::now().timestamp();
    let draft = &s.alert_draft;

    let chip = |key: String, label: String, active: bool, on_click: Box<dyn Fn(&mut AppState)>| {
        el()
            .key(key)
            .instant_changes()
            .motion(Spring::NONE)
            .h(26.0)
            .px(9.0)
            .center()
            .radius(4.0)
            .fill(if active { t.accent_soft } else { t.bg })
            .hover_fill(t.surface_alt)
            .border(1.0, if active { t.accent } else { t.border_strong })
            .cursor(Cursor::Pointer)
            .child(
                text(label)
                    .font(TextStyle::new(10.5, if active { 700.0 } else { 500.0 }))
                    .color(if active { t.accent } else { t.text_muted }),
            )
            .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                tx.instant();
                on_click(st);
            })
    };

    let tab_btn = |tab: AlertModalTab, label: String| {
        let cur = s.alert_modal_tab == tab;
        el()
            .key(format!("al-tab-{tab:?}"))
            .h(30.0)
            .px(12.0)
            .center()
            .radius(5.0)
            .fill(if cur { t.accent_soft } else { Color::TRANSPARENT })
            .hover_fill(t.surface_alt)
            .border(0.5, if cur { t.accent } else { Color::TRANSPARENT })
            .cursor(Cursor::Pointer)
            .child(
                text(label)
                    .font(TextStyle::new(11.5, if cur { 700.0 } else { 500.0 }))
                    .color(if cur { t.accent } else { t.text_muted }),
            )
            .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                tx.instant();
                st.alert_modal_tab = tab;
                if tab == AlertModalTab::Log {
                    st.unread_alert_count = 0;
                }
            })
    };

    let active_cnt = s.active_alert_count();
    let total_cnt = s.alerts.iter().filter(|a| !a.deleted).count();
    let log_cnt = s.alert_logs.len();

    let tabs_row = row()
        .w_full()
        .px(14.0)
        .py(8.0)
        .gap(6.0)
        .center_y()
        .child(tab_btn(AlertModalTab::Create, "Create Alarm".into()))
        .child(tab_btn(
            AlertModalTab::Active,
            if active_cnt > 0 {
                format!("Alarms ({active_cnt}/{total_cnt})")
            } else {
                format!("Alarms ({total_cnt})")
            },
        ))
        .child(tab_btn(AlertModalTab::Log, format!("Log ({log_cnt})")));

    let body: El = match s.alert_modal_tab {
        AlertModalTab::Create => {
            let mut form = col()
                .key("al-create-scroll")
                .w_full()
                .grow(1.0)
                .shrink()
                .min_h(0.0)
                .px(16.0)
                .py(10.0)
                .gap(11.0)
                .scroll(ScrollSpec::default());

            // Target Category Tabs: Price | Drawing Line | Indicator
            let target_tabs = row()
                .w_full()
                .gap(6.0)
                .child(chip(
                    "al-tgt-price".into(),
                    "Price Level".into(),
                    draft.tab == AlertDraftTab::Price,
                    Box::new(|st| st.alert_draft.tab = AlertDraftTab::Price),
                ))
                .child(chip(
                    "al-tgt-drw".into(),
                    "Drawing / Line".into(),
                    draft.tab == AlertDraftTab::Drawing,
                    Box::new(|st| st.alert_draft.tab = AlertDraftTab::Drawing),
                ))
                .child(chip(
                    "al-tgt-ind".into(),
                    "Indicator".into(),
                    draft.tab == AlertDraftTab::Indicator,
                    Box::new(|st| st.alert_draft.tab = AlertDraftTab::Indicator),
                ));
            form = form.child(
                col()
                    .w_full()
                    .gap(5.0)
                    .child(
                        text(format!(
                            "TARGET · {} · {}",
                            market.symbol,
                            tile.timeframe
                        ))
                        .font(TextStyle::new(9.5, 700.0).mono())
                        .color(t.text_dim),
                    )
                    .child(target_tabs),
            );

            let mut needs_condition = true;
            match draft.tab {
                AlertDraftTab::Price => {
                    form = form.child(
                        col()
                            .w_full()
                            .gap(4.0)
                            .child(text("TARGET PRICE").font(TextStyle::new(9.5, 700.0)).color(t.text_dim))
                            .child(
                                text_input(&draft.price_input, TextStyle::new(13.0, 600.0).mono())
                                    .key("input-alert-price")
                                    .single_line()
                                    .placeholder("0.00", t.text_dim)
                                    .color(t.text)
                                    .w_full()
                                    .h(32.0)
                                    .px(10.0)
                                    .align_y(Align::Center)
                                    .radius(5.0)
                                    .fill(t.bg)
                                    .border(1.0, t.border_strong)
                                    .on_edit(|st: &mut AppState| &mut st.alert_draft.price_input),
                            ),
                    );
                }
                AlertDraftTab::Drawing => {
                    let alertable: Vec<&Drawing> = active_rt
                        .map(|r| {
                            r.drawings
                                .iter()
                                .filter(|d| !d.deleted && is_alertable_drawing(d))
                                .collect()
                        })
                        .unwrap_or_default();

                    if alertable.is_empty() {
                        form = form.child(
                            el()
                                .w_full()
                                .px(12.0)
                                .py(14.0)
                                .radius(6.0)
                                .fill(t.bg)
                                .border(1.0, t.border)
                                .child(
                                    text("No lines or drawings on this chart yet. Draw a Trendline, H-Line, Ray, Channel, Fib, Rectangle, or Position box, then click the bell icon on its toolbar.")
                                        .font(TextStyle::new(11.0, 400.0))
                                        .color(t.text_muted),
                                ),
                        );
                    } else {
                        let mut drw_list = col().w_full().gap(4.0);
                        let mut sel_drw_obj: Option<&Drawing> = None;
                        for drw in &alertable {
                            let is_sel = draft.drawing_id.as_deref() == Some(drw.id.as_str());
                            if is_sel {
                                sel_drw_obj = Some(drw);
                            }
                            let did = drw.id.clone();
                            let default_sub = default_sub_target_for_drawing(&drw.geometry);
                            let live_p = resolve_drawing_target_price(
                                drw,
                                if is_sel { draft.drawing_sub_target } else { default_sub },
                                now_sec,
                                Some(draft.fib_ratio),
                            );
                            let title = drw
                                .label
                                .clone()
                                .filter(|l| !l.trim().is_empty())
                                .unwrap_or_else(|| drawing_kind_slug(&drw.geometry).to_uppercase());
                            let p_txt = live_p
                                .map(|p| format_price(p, market.price_decimals))
                                .unwrap_or_else(|| "out of range".into());
                            drw_list = drw_list.child(
                                row()
                                    .key(format!("al-drw-pick-{}", drw.id))
                                    .w_full()
                                    .h(30.0)
                                    .px(9.0)
                                    .gap(8.0)
                                    .center_y()
                                    .radius(5.0)
                                    .fill(if is_sel { t.accent_soft } else { t.bg })
                                    .hover_fill(t.surface_alt)
                                    .border(1.0, if is_sel { t.accent } else { t.border })
                                    .cursor(Cursor::Pointer)
                                    .child(
                                        el()
                                            .size(10.0, 10.0)
                                            .radius(5.0)
                                            .fill(hex_color(&drw.color, t.accent)),
                                    )
                                    .child(
                                        text(title)
                                            .font(TextStyle::new(11.0, if is_sel { 700.0 } else { 500.0 }))
                                            .color(if is_sel { t.accent } else { t.text })
                                            .grow(1.0),
                                    )
                                    .child(
                                        text(format!("now: {p_txt}"))
                                            .font(TextStyle::new(10.0, 600.0).mono())
                                            .color(t.text_muted),
                                    )
                                    .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                                        tx.instant();
                                        st.alert_draft.drawing_id = Some(did.clone());
                                        st.alert_draft.drawing_sub_target = default_sub;
                                    }),
                            );
                        }
                        form = form.child(
                            col()
                                .w_full()
                                .gap(5.0)
                                .child(text("SELECT DRAWING / LINE").font(TextStyle::new(9.5, 700.0)).color(t.text_dim))
                                .child(drw_list),
                        );

                        if let Some(sel) = sel_drw_obj {
                            let subs = sub_targets_for_drawing(&sel.geometry);
                            if subs.len() > 1 {
                                let mut sub_row = row().gap(5.0);
                                for &sub in subs {
                                    sub_row = sub_row.child(chip(
                                        format!("al-sub-{sub:?}"),
                                        sub.label().to_string(),
                                        draft.drawing_sub_target == sub,
                                        Box::new(move |st| st.alert_draft.drawing_sub_target = sub),
                                    ));
                                }
                                form = form.child(
                                    col()
                                        .w_full()
                                        .gap(4.0)
                                        .child(text("LINE / BOUNDARY").font(TextStyle::new(9.5, 700.0)).color(t.text_dim))
                                        .child(sub_row),
                                );
                            }
                            if matches!(sel.geometry, DrawingGeometry::Fib { .. }) {
                                let ratios = [0.236, 0.382, 0.5, 0.618, 0.65, 0.786, 1.0, 1.618];
                                let mut r_row = row().gap(4.0);
                                for &ratio in &ratios {
                                    let active = (draft.fib_ratio - ratio).abs() < 0.001;
                                    r_row = r_row.child(chip(
                                        format!("al-fib-{ratio}"),
                                        format!("{ratio}"),
                                        active,
                                        Box::new(move |st| {
                                            st.alert_draft.drawing_sub_target = DrawingAlertSubTarget::FibLevel;
                                            st.alert_draft.fib_ratio = ratio;
                                        }),
                                    ));
                                }
                                form = form.child(
                                    col()
                                        .w_full()
                                        .gap(4.0)
                                        .child(text("FIB RATIO").font(TextStyle::new(9.5, 700.0)).color(t.text_dim))
                                        .child(r_row),
                                );
                            }
                        }
                    }
                }
                AlertDraftTab::Indicator => {
                    let row1 = [
                        AlertIndicatorKind::EmaPrice,
                        AlertIndicatorKind::EmaCross,
                        AlertIndicatorKind::Vrvp,
                        AlertIndicatorKind::VmcSignal,
                    ];
                    let row2 = [
                        AlertIndicatorKind::VmcOsc,
                        AlertIndicatorKind::VmcStochCross,
                        AlertIndicatorKind::RsiThreshold,
                        AlertIndicatorKind::SupertrendFlip,
                    ];
                    let mut r1 = row().gap(5.0);
                    for k in row1 {
                        r1 = r1.child(chip(
                            format!("al-ik-{k:?}"),
                            k.label().into(),
                            draft.indicator_kind == k,
                            Box::new(move |st| st.alert_draft.indicator_kind = k),
                        ));
                    }
                    let mut r2 = row().gap(5.0);
                    for k in row2 {
                        r2 = r2.child(chip(
                            format!("al-ik-{k:?}"),
                            k.label().into(),
                            draft.indicator_kind == k,
                            Box::new(move |st| st.alert_draft.indicator_kind = k),
                        ));
                    }
                    form = form.child(
                        col()
                            .w_full()
                            .gap(5.0)
                            .child(text("INDICATOR").font(TextStyle::new(9.5, 700.0)).color(t.text_dim))
                            .child(r1)
                            .child(r2),
                    );

                    match draft.indicator_kind {
                        AlertIndicatorKind::EmaPrice => {
                            let periods = [9usize, 20, 21, 50, 100, 200];
                            let mut pr = row().gap(5.0);
                            for p in periods {
                                pr = pr.child(chip(
                                    format!("al-emap-{p}"),
                                    format!("EMA {p}"),
                                    draft.ema_period == p,
                                    Box::new(move |st| st.alert_draft.ema_period = p),
                                ));
                            }
                            form = form.child(
                                col()
                                    .w_full()
                                    .gap(4.0)
                                    .child(text("EMA PERIOD").font(TextStyle::new(9.5, 700.0)).color(t.text_dim))
                                    .child(pr),
                            );
                        }
                        AlertIndicatorKind::EmaCross => {
                            let pairs = [(9usize, 21usize), (20, 50), (50, 200), (12, 26)];
                            let mut pr = row().gap(5.0);
                            for (f, sl) in pairs {
                                pr = pr.child(chip(
                                    format!("al-emac-{f}-{sl}"),
                                    format!("{f} × {sl}"),
                                    draft.ema_fast == f && draft.ema_slow == sl,
                                    Box::new(move |st| {
                                        st.alert_draft.ema_fast = f;
                                        st.alert_draft.ema_slow = sl;
                                    }),
                                ));
                            }
                            form = form.child(
                                col()
                                    .w_full()
                                    .gap(4.0)
                                    .child(text("EMA PAIR").font(TextStyle::new(9.5, 700.0)).color(t.text_dim))
                                    .child(pr),
                            );
                        }
                        AlertIndicatorKind::Vrvp => {
                            let mut lr = row().gap(5.0);
                            for lvl in [VrvpAlertLevel::Poc, VrvpAlertLevel::Vah, VrvpAlertLevel::Val] {
                                lr = lr.child(chip(
                                    format!("al-vrvp-{lvl:?}"),
                                    lvl.label().into(),
                                    draft.vrvp_level == lvl,
                                    Box::new(move |st| st.alert_draft.vrvp_level = lvl),
                                ));
                            }
                            form = form.child(
                                col()
                                    .w_full()
                                    .gap(4.0)
                                    .child(text("VOLUME PROFILE LEVEL").font(TextStyle::new(9.5, 700.0)).color(t.text_dim))
                                    .child(lr),
                            );
                        }
                        AlertIndicatorKind::VmcSignal => {
                            needs_condition = false;
                            let sigs_a = [
                                VmcSignalAlertKind::BigBuy,
                                VmcSignalAlertKind::BigSell,
                                VmcSignalAlertKind::WtBullCross,
                                VmcSignalAlertKind::WtBearCross,
                            ];
                            let sigs_b = [
                                VmcSignalAlertKind::GoldBuy,
                                VmcSignalAlertKind::WtBullDiv,
                                VmcSignalAlertKind::WtBearDiv,
                                VmcSignalAlertKind::RsiBullDiv,
                            ];
                            let mut sa = row().gap(4.0);
                            for sg in sigs_a {
                                sa = sa.child(chip(
                                    format!("al-vmcs-{sg:?}"),
                                    sg.label().into(),
                                    draft.vmc_signal == sg,
                                    Box::new(move |st| st.alert_draft.vmc_signal = sg),
                                ));
                            }
                            let mut sb = row().gap(4.0);
                            for sg in sigs_b {
                                sb = sb.child(chip(
                                    format!("al-vmcs-{sg:?}"),
                                    sg.label().into(),
                                    draft.vmc_signal == sg,
                                    Box::new(move |st| st.alert_draft.vmc_signal = sg),
                                ));
                            }
                            form = form.child(
                                col()
                                    .w_full()
                                    .gap(4.0)
                                    .child(text("VMC CIPHER B SIGNAL").font(TextStyle::new(9.5, 700.0)).color(t.text_dim))
                                    .child(sa)
                                    .child(sb),
                            );
                        }
                        AlertIndicatorKind::VmcOsc => {
                            let mut mr = row().gap(4.0);
                            for m in [
                                VmcOscMetric::Wt1,
                                VmcOscMetric::Wt2,
                                VmcOscMetric::RsiMfi,
                                VmcOscMetric::Rsi,
                                VmcOscMetric::StochK,
                            ] {
                                mr = mr.child(chip(
                                    format!("al-vmcm-{m:?}"),
                                    m.label().into(),
                                    draft.vmc_metric == m,
                                    Box::new(move |st| st.alert_draft.vmc_metric = m),
                                ));
                            }
                            form = form
                                .child(
                                    col()
                                        .w_full()
                                        .gap(4.0)
                                        .child(text("OSCILLATOR").font(TextStyle::new(9.5, 700.0)).color(t.text_dim))
                                        .child(mr),
                                )
                                .child(
                                    row()
                                        .w_full()
                                        .gap(8.0)
                                        .center_y()
                                        .child(text("Threshold").font(TextStyle::new(11.0, 500.0)).color(t.text_muted))
                                        .child(
                                            text_input(&draft.osc_threshold_input, TextStyle::new(11.5, 600.0).mono())
                                                .key("input-alert-osc-thr")
                                                .single_line()
                                                .w(90.0)
                                                .h(28.0)
                                                .px(8.0)
                                                .align_y(Align::Center)
                                                .radius(4.0)
                                                .fill(t.bg)
                                                .border(1.0, t.border_strong)
                                                .color(t.text)
                                                .on_edit(|st: &mut AppState| &mut st.alert_draft.osc_threshold_input),
                                        ),
                                );
                        }
                        AlertIndicatorKind::VmcStochCross => {}
                        AlertIndicatorKind::RsiThreshold => {
                            let presets = [("30", 30.0_f64), ("50", 50.0), ("70", 70.0), ("80", 80.0)];
                            let mut pr = row().gap(5.0).center_y();
                            for (lbl, v) in presets {
                                pr = pr.child(chip(
                                    format!("al-rsip-{lbl}"),
                                    lbl.into(),
                                    draft.osc_threshold_input.text.trim() == lbl,
                                    Box::new(move |st| {
                                        st.alert_draft.osc_threshold_input = TextEdit::new(format!("{v:.0}"));
                                    }),
                                ));
                            }
                            pr = pr.child(
                                text_input(&draft.osc_threshold_input, TextStyle::new(11.5, 600.0).mono())
                                    .key("input-alert-rsi-thr")
                                    .single_line()
                                    .w(68.0)
                                    .h(26.0)
                                    .px(8.0)
                                    .align_y(Align::Center)
                                    .radius(4.0)
                                    .fill(t.bg)
                                    .border(1.0, t.border_strong)
                                    .color(t.text)
                                    .on_edit(|st: &mut AppState| &mut st.alert_draft.osc_threshold_input),
                            );
                            form = form.child(
                                col()
                                    .w_full()
                                    .gap(4.0)
                                    .child(text(format!("RSI({}) THRESHOLD", draft.rsi_period)).font(TextStyle::new(9.5, 700.0)).color(t.text_dim))
                                    .child(pr),
                            );
                        }
                        AlertIndicatorKind::SupertrendFlip => {
                            needs_condition = false;
                            let opts = [
                                (None, "Any Flip"),
                                (Some(true), "Bullish Flip"),
                                (Some(false), "Bearish Flip"),
                            ];
                            let mut sr = row().gap(5.0);
                            for (dir, lbl) in opts {
                                sr = sr.child(chip(
                                    format!("al-st-{dir:?}"),
                                    lbl.into(),
                                    draft.supertrend_dir == dir,
                                    Box::new(move |st| st.alert_draft.supertrend_dir = dir),
                                ));
                            }
                            form = form.child(
                                col()
                                    .w_full()
                                    .gap(4.0)
                                    .child(text("SUPERTREND FLIP").font(TextStyle::new(9.5, 700.0)).color(t.text_dim))
                                    .child(sr),
                            );
                        }
                    }
                }
            }

            if needs_condition {
                let conds = [
                    AlertCrossingCondition::Crossing,
                    AlertCrossingCondition::CrossingUp,
                    AlertCrossingCondition::CrossingDown,
                    AlertCrossingCondition::GreaterThan,
                    AlertCrossingCondition::LessThan,
                ];
                let mut cr = row().w_full().gap(4.0).flex_wrap();
                for cond in conds {
                    cr = cr.child(chip(
                        format!("al-cond-{cond:?}"),
                        cond.label().into(),
                        draft.condition == cond,
                        Box::new(move |st| st.alert_draft.condition = cond),
                    ));
                }
                form = form.child(
                    col()
                        .w_full()
                        .gap(4.0)
                        .child(text("CONDITION").font(TextStyle::new(9.5, 700.0)).color(t.text_dim))
                        .child(cr),
                );
            }

            // Trigger Frequency
            let freqs = [
                AlertFrequency::Once,
                AlertFrequency::OncePerBar,
                AlertFrequency::OncePerBarClose,
                AlertFrequency::EveryTime,
            ];
            let mut fr = row().w_full().gap(4.0).flex_wrap();
            for f in freqs {
                fr = fr.child(chip(
                    format!("al-freq-{f:?}"),
                    f.label().into(),
                    draft.frequency == f,
                    Box::new(move |st| st.alert_draft.frequency = f),
                ));
            }
            form = form.child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(text("TRIGGER FREQUENCY").font(TextStyle::new(9.5, 700.0)).color(t.text_dim))
                    .child(fr),
            );

            // Sound & Desktop Notify
            let sounds = [
                AlertSoundKind::Chime,
                AlertSoundKind::Bell,
                AlertSoundKind::Ping,
                AlertSoundKind::Urgent,
                AlertSoundKind::None,
            ];
            let mut snd_r = row().w_full().gap(4.0).center_y().flex_wrap();
            for sk in sounds {
                snd_r = snd_r.child(chip(
                    format!("al-snd-{sk:?}"),
                    sk.label().into(),
                    draft.sound == sk,
                    Box::new(move |st| st.alert_draft.sound = sk),
                ));
            }
            snd_r = snd_r.child(spacer()).child(chip(
                "al-desk-notify".into(),
                if draft.desktop_notify { "Notify: On".into() } else { "Notify: Off".into() },
                draft.desktop_notify,
                Box::new(|st| st.alert_draft.desktop_notify = !st.alert_draft.desktop_notify),
            ));
            form = form.child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(text("ALERT SOUND & NOTIFICATION").font(TextStyle::new(9.5, 700.0)).color(t.text_dim))
                    .child(snd_r),
            );

            // Optional Label, Custom Message & Webhook URL
            form = form
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            text_input(&draft.name_input, TextStyle::new(11.5, 500.0))
                                .key("input-alert-name")
                                .single_line()
                                .placeholder("Alarm name (optional)", t.text_dim)
                                .color(t.text)
                                .grow(1.0)
                                .h(29.0)
                                .px(9.0)
                                .align_y(Align::Center)
                                .radius(4.0)
                                .fill(t.bg)
                                .border(1.0, t.border_strong)
                                .on_edit(|st: &mut AppState| &mut st.alert_draft.name_input),
                        )
                        .child(
                            text_input(&draft.note_input, TextStyle::new(11.5, 500.0))
                                .key("input-alert-note")
                                .single_line()
                                .placeholder("Custom alert message (optional)", t.text_dim)
                                .color(t.text)
                                .grow(1.0)
                                .h(29.0)
                                .px(9.0)
                                .align_y(Align::Center)
                                .radius(4.0)
                                .fill(t.bg)
                                .border(1.0, t.border_strong)
                                .on_edit(|st: &mut AppState| &mut st.alert_draft.note_input),
                        ),
                )
                .child(
                    text_input(&draft.webhook_input, TextStyle::new(11.0, 500.0).mono())
                        .key("input-alert-webhook")
                        .single_line()
                        .placeholder("Webhook URL — Discord / Slack / JSON (optional)", t.text_dim)
                        .color(t.text)
                        .w_full()
                        .h(28.0)
                        .px(9.0)
                        .align_y(Align::Center)
                        .radius(4.0)
                        .fill(t.bg)
                        .border(1.0, t.border_strong)
                        .on_edit(|st: &mut AppState| &mut st.alert_draft.webhook_input),
                );

            col()
                .w_full()
                .grow(1.0)
                .shrink()
                .min_h(0.0)
                .child(form)
                .child(el().w_full().h(1.0).fill(t.border))
                .child(
                    row()
                        .w_full()
                        .px(16.0)
                        .py(10.0)
                        .justify_between()
                        .center_y()
                        .child(
                            text("Synced via SQLite & QR with OmaCharts Android")
                                .font(TextStyle::new(10.0, 500.0))
                                .color(t.text_dim),
                        )
                        .child(
                            el()
                                .key("btn-create-alert-submit")
                                .h(32.0)
                                .px(16.0)
                                .center()
                                .radius(5.0)
                                .fill(t.accent)
                                .cursor(Cursor::Pointer)
                                .child(
                                    text("Create Alarm")
                                        .font(TextStyle::new(12.0, 700.0))
                                        .color(t.accent_fg),
                                )
                                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                                    tx.instant();
                                    st.create_alert_from_draft();
                                }),
                        ),
                )
        }
        AlertModalTab::Active => {
            let mut list = col()
                .key("al-active-scroll")
                .w_full()
                .grow(1.0)
                .shrink()
                .min_h(0.0)
                .px(14.0)
                .py(8.0)
                .gap(5.0)
                .scroll(ScrollSpec::default());

            let visible: Vec<_> = s.alerts.iter().filter(|a| !a.deleted).collect();
            if visible.is_empty() {
                list = list.child(
                    el()
                        .w_full()
                        .py(48.0)
                        .center()
                        .child(
                            text("No alarms yet. Create one on Price, a Drawing Line, or any Indicator.")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(t.text_dim),
                        ),
                );
            } else {
                for a in visible {
                    let st_kind = a.effective_status();
                    let status_col = match st_kind {
                        AlertStatus::Active => t.bull,
                        AlertStatus::Paused | AlertStatus::Expired => t.text_dim,
                        AlertStatus::Triggered => c("#F59E0B"),
                    };
                    let status_txt = match st_kind {
                        AlertStatus::Active => "ARMED",
                        AlertStatus::Paused => "PAUSED",
                        AlertStatus::Triggered => "FIRED",
                        AlertStatus::Expired => "EXPIRED",
                    };
                    let m = s.market_for_key(&a.market_key);
                    let target = a.effective_target();
                    let summary = format_target_summary(&target, m.price_decimals);
                    let title = if !a.name.trim().is_empty() {
                        a.name.clone()
                    } else {
                        summary.clone()
                    };
                    let aid_toggle = a.id.clone();
                    let aid_del = a.id.clone();

                    list = list.child(
                        row()
                            .key(format!("al-row-{}", a.id))
                            .w_full()
                            .px(10.0)
                            .py(8.0)
                            .gap(10.0)
                            .center_y()
                            .radius(5.0)
                            .fill(t.bg)
                            .border(1.0, t.border)
                            .child(
                                el()
                                    .size(7.0, 7.0)
                                    .radius(3.5)
                                    .fill(status_col),
                            )
                            .child(
                                col()
                                    .grow(1.0)
                                    .shrink()
                                    .gap(2.0)
                                    .child(
                                        row()
                                            .gap(6.0)
                                            .center_y()
                                            .child(
                                                text(format!("{} · {}", m.symbol, a.timeframe))
                                                    .font(TextStyle::new(11.0, 700.0).mono())
                                                    .color(t.text),
                                            )
                                            .child(
                                                text(status_txt)
                                                    .font(TextStyle::new(9.0, 700.0).mono())
                                                    .color(status_col),
                                            )
                                            .child(
                                                text(a.frequency.label())
                                                    .font(TextStyle::new(9.5, 500.0))
                                                    .color(t.text_dim),
                                            ),
                                    )
                                    .child(
                                        text(if title == summary {
                                            summary
                                        } else {
                                            format!("{title} — {summary}")
                                        })
                                        .font(TextStyle::new(11.0, 500.0))
                                        .color(t.text_muted),
                                    ),
                            )
                            .child(
                                el()
                                    .key(format!("al-tog-{}", a.id))
                                    .size(26.0, 26.0)
                                    .center()
                                    .radius(4.0)
                                    .hover_fill(t.surface_alt)
                                    .cursor(Cursor::Pointer)
                                    .child(if st_kind == AlertStatus::Active {
                                        icon_pause(t.text_muted)
                                    } else {
                                        icon_play(t.bull)
                                    })
                                    .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                                        tx.instant();
                                        st.toggle_alert_pause(&aid_toggle);
                                    }),
                            )
                            .child(
                                el()
                                    .key(format!("al-del-{}", a.id))
                                    .size(26.0, 26.0)
                                    .center()
                                    .radius(4.0)
                                    .hover_fill(t.bear.alpha(0.18))
                                    .cursor(Cursor::Pointer)
                                    .child(icon_trash(t.bear))
                                    .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                                        tx.instant();
                                        st.delete_alert(&aid_del);
                                    }),
                            ),
                    );
                }
            }
            list
        }
        AlertModalTab::Log => {
            let mut list = col()
                .key("al-log-scroll")
                .w_full()
                .grow(1.0)
                .shrink()
                .min_h(0.0)
                .px(14.0)
                .py(8.0)
                .gap(5.0)
                .scroll(ScrollSpec::default());

            if s.alert_logs.is_empty() {
                list = list.child(
                    el()
                        .w_full()
                        .py(48.0)
                        .center()
                        .child(
                            text("No triggered alarms recorded yet.")
                                .font(TextStyle::new(12.0, 500.0))
                                .color(t.text_dim),
                        ),
                );
            } else {
                list = list.child(
                    row()
                        .w_full()
                        .justify_end()
                        .pb(4.0)
                        .child(
                            el()
                                .key("btn-clear-alert-logs")
                                .h(24.0)
                                .px(9.0)
                                .center()
                                .radius(4.0)
                                .fill(t.bg)
                                .hover_fill(t.surface_alt)
                                .border(0.5, t.border_strong)
                                .cursor(Cursor::Pointer)
                                .child(text("Clear Log").font(TextStyle::new(10.0, 600.0)).color(t.text_muted))
                                .on_press_tx(|st: &mut AppState, tx: &mut Tx| {
                                    tx.instant();
                                    st.clear_alert_logs();
                                }),
                        ),
                );
                for lg in s.alert_logs.iter().take(80) {
                    let ts = chrono::DateTime::from_timestamp(lg.triggered_at, 0)
                        .map(|dt| dt.with_timezone(&chrono::Local).format("%b %d %H:%M:%S").to_string())
                        .unwrap_or_default();
                    let sym = lg
                        .market_key
                        .split_once(':')
                        .map(|(_, s)| s)
                        .unwrap_or(&lg.market_key);
                    list = list.child(
                        col()
                            .key(format!("al-lg-{}", lg.id))
                            .w_full()
                            .px(10.0)
                            .py(7.0)
                            .gap(2.0)
                            .radius(5.0)
                            .fill(t.bg)
                            .border(1.0, t.border)
                            .child(
                                row()
                                    .w_full()
                                    .justify_between()
                                    .center_y()
                                    .child(
                                        text(format!("{sym} ({}) · {}", lg.timeframe, lg.alert_name))
                                            .font(TextStyle::new(11.0, 700.0))
                                            .color(if t.is_light { c("#B45309") } else { c("#F59E0B") }),
                                    )
                                    .child(
                                        text(ts)
                                            .font(TextStyle::new(9.5, 500.0).mono())
                                            .color(t.text_dim),
                                    ),
                            )
                            .child(
                                text(lg.message.clone())
                                    .font(TextStyle::new(11.0, 500.0))
                                    .color(t.text_muted),
                            ),
                    );
                }
            }
            list
        }
    };

    modal_scrim(
        s,
        col()
            .key("alerts-modal-window")
            .instant_changes()
            .motion(Spring::NONE)
            .w(600.0)
            .h(540.0)
            .radius(7.0)
            .fill(t.surface)
            .border(1.0, t.border_strong)
            .child(
                row()
                    .w_full()
                    .h(44.0)
                    .px(16.0)
                    .justify_between()
                    .center_y()
                    .child(
                        row()
                            .gap(8.0)
                            .center_y()
                            .child(icon_bell(t.accent, true))
                            .child(
                                text("Alarms · Lines, Price & Indicators")
                                    .font(TextStyle::new(13.5, 700.0))
                                    .color(t.text),
                            ),
                    )
                    .child(close_btn(t)),
            )
            .child(el().w_full().h(1.0).fill(t.border))
            .child(tabs_row)
            .child(el().w_full().h(1.0).fill(t.border))
            .child(body),
    )
}

fn sync_modal(s: &AppState) -> El {
    let t = &s.theme;
    let payload = s.pairing_payload();
    let uri = payload.to_qr_uri();
    let widget_count = s.widget_watchlist.len();
    let drawing_count: usize = s.runtimes.values().map(|r| r.drawings.len()).sum();

    modal_scrim(
        s,
        col()
            .w(500.0)
            .padding(18.0)
            .gap(12.0)
            .radius(t.corner_radius + 2.0)
            .fill(t.surface)
            .border(1.0, t.border_strong)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .center_y()
                    .child(
                        text("Desktop Sync (QR)")
                            .font(TextStyle::new(13.5, 700.0))
                            .color(t.text),
                    )
                    .child(close_btn(t)),
            )
            .child(
                text("Open Menu → Desktop Sync in the OmaCharts mobile app and scan this QR code to sync drawings, indicators, alerts, and Home Screen Widget tokens directly over LAN or Tailscale.")
                    .font(TextStyle::new(11.5, 400.0))
                    .color(t.text_muted)
                    .wrap(),
            )
            .child(
                row()
                    .w_full()
                    .gap(18.0)
                    .center_y()
                    .child(qr_code_view(&uri, 200.0))
                    .child(
                        col()
                            .grow(1.0)
                            .gap(8.0)
                            .child(
                                text(format!("{}:{}", payload.host, payload.port))
                                    .font(TextStyle::new(12.0, 700.0).mono())
                                    .color(t.accent),
                            )
                            .child(
                                text(format!("Device: {}", payload.device_name))
                                    .font(TextStyle::new(11.5, 500.0))
                                    .color(t.text),
                            )
                            .child(
                                text(format!(
                                    "{drawing_count} active drawings · {widget_count} widget tokens"
                                ))
                                .font(TextStyle::new(10.5, 500.0))
                                .color(t.text_muted),
                            )
                            .child(
                                text("HMAC-SHA256 authenticated · zero cloud servers")
                                    .font(TextStyle::new(10.0, 400.0))
                                    .color(t.text_dim),
                            ),
                    ),
            ),
    )
}

fn text_note_modal(s: &AppState, tile_id: String, point: omacharts_core::drawings::ChartPoint) -> El {
    let t = &s.theme;
    let tid_submit = tile_id.clone();
    modal_scrim(
        s,
        col()
            .w(340.0)
            .padding(14.0)
            .gap(10.0)
            .radius(t.corner_radius + 2.0)
            .fill(t.surface)
            .border(1.0, t.border_strong)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .child(text("Add Chart Annotation").font(TextStyle::new(12.5, 700.0)).color(t.text))
                    .child(close_btn(t)),
            )
            .child(
                text_input(&s.text_note_input, TextStyle::new(12.5, 500.0))
                    .key("input-text-note")
                    .single_line()
                    .w_full()
                    .h(32.0)
                    .px(8.0)
                    .align_y(Align::Center)
                    .radius(5.0)
                    .fill(t.bg)
                    .border(1.0, t.accent)
                    .color(t.text)
                    .on_edit(|st: &mut AppState| &mut st.text_note_input)
                    .on_submit(move |st: &mut AppState, _| {
                        commit_text_note(st, &tid_submit, point);
                    }),
            )
            .child(
                row()
                    .w_full()
                    .justify_end()
                    .gap(8.0)
                    .child(preset_btn("Cancel", t, |st| {
                        st.finish_drawing_placement();
                        st.modal = ActiveModal::None;
                    }))
                    .child(
                        el()
                            .key("btn-place-text")
                            .h(28.0)
                            .px(12.0)
                            .center()
                            .radius(5.0)
                            .fill(t.accent)
                            .cursor(Cursor::Pointer)
                            .child(text("Place Text").font(TextStyle::new(11.0, 700.0)).color(t.accent_fg))
                            .on_press(move |st: &mut AppState| commit_text_note(st, &tile_id, point)),
                    ),
            ),
    )
}

fn edit_text_note_modal(s: &AppState, tile_id: String, drawing_id: String) -> El {
    let t = &s.theme;
    let tid_sub = tile_id.clone();
    let did_sub = drawing_id.clone();
    modal_scrim(
        s,
        col()
            .w(340.0)
            .padding(14.0)
            .gap(10.0)
            .radius(t.corner_radius + 2.0)
            .fill(t.surface)
            .border(1.0, t.border_strong)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .child(text("Edit Annotation").font(TextStyle::new(12.5, 700.0)).color(t.text))
                    .child(close_btn(t)),
            )
            .child(
                text_input(&s.text_note_input, TextStyle::new(12.5, 500.0))
                    .key("input-text-note")
                    .single_line()
                    .w_full()
                    .h(32.0)
                    .px(8.0)
                    .align_y(Align::Center)
                    .radius(5.0)
                    .fill(t.bg)
                    .border(1.0, t.accent)
                    .color(t.text)
                    .on_edit(|st: &mut AppState| &mut st.text_note_input)
                    .on_submit(move |st: &mut AppState, _| {
                        commit_edit_text_note(st, &tid_sub, &did_sub);
                    }),
            )
            .child(
                row()
                    .w_full()
                    .justify_end()
                    .gap(8.0)
                    .child(preset_btn("Cancel", t, |st| st.modal = ActiveModal::None))
                    .child(
                        el()
                            .key("btn-save-text")
                            .h(28.0)
                            .px(12.0)
                            .center()
                            .radius(5.0)
                            .fill(t.accent)
                            .cursor(Cursor::Pointer)
                            .child(text("Save").font(TextStyle::new(11.0, 700.0)).color(t.accent_fg))
                            .on_press(move |st: &mut AppState| commit_edit_text_note(st, &tile_id, &drawing_id)),
                    ),
            ),
    )
}

fn candle_style_popover(s: &AppState) -> El {
    let t = &s.theme;
    let cur = s.active_tile().candle_style;
    let styles = [
        (CandleStyle::Candles, "Candles", "Standard OHLC candlesticks"),
        (CandleStyle::HeikinAshi, "Heikin Ashi", "Smoothed trend-filtering candles (H)"),
        (CandleStyle::Hollow, "Hollow Candles", "Outlined up candles, solid down"),
        (CandleStyle::Line, "Line Chart", "Clean close-price line with tint"),
    ];

    let mut list = col().w_full().gap(4.0);
    for (style, name, desc) in styles {
        let active = cur == style;
        list = list.child(
            row()
                .key(format!("cs-opt-{style:?}"))
                .w_full()
                .px(10.0)
                .py(7.0)
                .gap(8.0)
                .center_y()
                .justify_between()
                .radius(5.0)
                .fill(if active { t.accent_soft } else { Color::TRANSPARENT })
                .hover_fill(t.surface_alt)
                .border(0.5, if active { t.accent.alpha(0.6) } else { Color::TRANSPARENT })
                .cursor(Cursor::Pointer)
                .child(
                    col()
                        .gap(1.0)
                        .child(
                            text(name)
                                .font(TextStyle::new(11.5, if active { 700.0 } else { 600.0 }))
                                .color(if active { t.accent } else { t.text }),
                        )
                        .child(text(desc).font(TextStyle::new(9.5, 400.0)).color(t.text_dim)),
                )
                .child(
                    text(if active { "✓" } else { "" })
                        .font(TextStyle::new(12.0, 700.0))
                        .color(t.accent),
                )
                .on_press(move |st: &mut AppState| {
                    st.set_candle_style(style);
                    st.modal = ActiveModal::None;
                }),
        );
    }

    modal_scrim(
        s,
        col()
            .absolute(460.0, 46.0)
            .w(260.0)
            .padding(10.0)
            .gap(8.0)
            .radius(t.corner_radius)
            .fill(t.surface)
            .border(1.0, t.border_strong)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .center_y()
                    .child(text("Chart Candle Style").font(TextStyle::new(11.0, 700.0)).color(t.text_muted))
                    .child(close_btn(t)),
            )
            .child(list),
    )
}

fn theme_settings_modal(s: &AppState) -> El {
    let t = &s.theme;
    let cur_preset = s.workspace.theme.preset;

    let (oma_bg, oma_acc) = live_omarchy_swatches();
    let presets = [
        (ThemePreset::Omarchy, "Omarchy Sync", "Live colors.toml", oma_bg, oma_acc),
        (ThemePreset::ClassicDark, "Classic Dark", "Neutral charcoal", c("#0D0D10"), c("#E4E4E7")),
        (ThemePreset::ClassicLight, "Classic Light", "Crisp paper white", c("#FFFFFF"), c("#18181B")),
        (ThemePreset::LavenderPlum, "Lavender Plum", "Deep plum & lilac", c("#100C16"), c("#C084FC")),
    ];

    let mut preset_row = row().w_full().gap(8.0);
    for (preset, title, sub, sw_bg, sw_acc) in presets {
        let active = cur_preset == preset;
        preset_row = preset_row.child(
            col()
                .key(format!("theme-preset-{preset:?}"))
                .grow(1.0)
                .padding(10.0)
                .gap(6.0)
                .radius(6.0)
                .fill(if active { t.accent_soft } else { t.bg })
                .hover_fill(t.surface_alt)
                .border(if active { 1.5 } else { 1.0 }, if active { t.accent } else { t.border })
                .cursor(Cursor::Pointer)
                .child(
                    row()
                        .gap(5.0)
                        .center_y()
                        .child(
                            el()
                                .size(16.0, 16.0)
                                .radius(8.0)
                                .fill(sw_bg)
                                .border(1.0, t.border_strong),
                        )
                        .child(el().size(16.0, 16.0).radius(8.0).fill(sw_acc)),
                )
                .child(
                    text(title)
                        .font(TextStyle::new(11.5, 700.0))
                        .color(if active { t.accent } else { t.text }),
                )
                .child(text(sub).font(TextStyle::new(9.5, 400.0)).color(t.text_dim))
                .on_press(move |st: &mut AppState| st.set_theme_preset(preset)),
        );
    }

    // Accent swatches (zero forced blue — lavender, plum, silver, ink, emerald, rose, amber)
    let accent_swatches = [
        ("#C084FC", "Lavender"),
        ("#9333EA", "Plum"),
        ("#A78BFA", "Violet"),
        ("#E4E4E7", "Silver"),
        ("#18181B", "Ink"),
        ("#10B981", "Emerald"),
        ("#F43F5E", "Rose"),
        ("#F59E0B", "Amber"),
    ];
    let mut acc_row = row().w_full().gap(6.0).flex_wrap();
    for (hex, name) in accent_swatches {
        let is_cur = t.accent_hex.eq_ignore_ascii_case(hex);
        acc_row = acc_row.child(
            row()
                .key(format!("swatch-acc-{name}"))
                .h(26.0)
                .px(8.0)
                .gap(5.0)
                .center_y()
                .radius(5.0)
                .fill(if is_cur { t.accent_soft } else { t.bg })
                .hover_fill(t.surface_alt)
                .border(1.0, if is_cur { t.accent } else { t.border })
                .cursor(Cursor::Pointer)
                .child(el().size(11.0, 11.0).radius(5.5).fill(c(hex)).border(0.5, t.border_strong))
                .child(text(name).font(TextStyle::new(10.0, 600.0)).color(t.text))
                .on_press(move |st: &mut AppState| {
                    st.workspace.theme.custom_accent = Some(hex.into());
                    st.apply_theme();
                }),
        );
    }

    // Candle & VRVP palette presets
    let candle_palettes = [
        ("Classic Teal / Red", "#26A69A", "#EF5350", "#26A69A", "#EF5350"),
        ("Lavender / Rose", "#B198EB", "#FB7185", "#B198EB", "#D9778A"),
        ("Mint / Crimson", "#34D399", "#F43F5E", "#34D399", "#F43F5E"),
        ("Plum / Gold", "#C084FC", "#F59E0B", "#C084FC", "#E09F5A"),
        ("Monochrome", "#E4E4E7", "#71717A", "#A1A1AA", "#52525B"),
    ];
    let mut cp_row = row().w_full().gap(6.0).flex_wrap();
    for (name, bull, bear, vp_up, vp_dn) in candle_palettes {
        cp_row = cp_row.child(
            row()
                .key(format!("swatch-cp-{name}"))
                .h(26.0)
                .px(8.0)
                .gap(5.0)
                .center_y()
                .radius(5.0)
                .fill(t.bg)
                .hover_fill(t.surface_alt)
                .border(1.0, t.border)
                .cursor(Cursor::Pointer)
                .child(el().size(9.0, 9.0).radius(4.5).fill(c(bull)))
                .child(el().size(9.0, 9.0).radius(4.5).fill(c(bear)))
                .child(text(name).font(TextStyle::new(10.0, 600.0)).color(t.text))
                .on_press(move |st: &mut AppState| {
                    st.workspace.theme.custom_bull = Some(bull.into());
                    st.workspace.theme.custom_bear = Some(bear.into());
                    st.workspace.theme.custom_vrvp_up = Some(vp_up.into());
                    st.workspace.theme.custom_vrvp_down = Some(vp_dn.into());
                    st.apply_theme();
                }),
        );
    }

    // Direct custom hex inputs
    let hex_field = |key: &str, label: &str, edit: &TextEdit, acc: fn(&mut AppState) -> &mut TextEdit| {
        col()
            .grow(1.0)
            .gap(3.0)
            .child(text(label).font(TextStyle::new(9.5, 600.0)).color(t.text_dim))
            .child(
                text_input(edit, TextStyle::new(11.0, 600.0).mono())
                    .key(key)
                    .label(label)
                    .single_line()
                    .w_full()
                    .h(28.0)
                    .px(7.0)
                    .align_y(Align::Center)
                    .radius(4.0)
                    .fill(t.bg)
                    .border(1.0, t.border_strong)
                    .color(t.text)
                    .on_edit(acc)
                    .on_submit(|st: &mut AppState, _| st.apply_custom_theme_hexes()),
            )
    };

    let custom_hex_row = row()
        .w_full()
        .gap(8.0)
        .child(hex_field("hex-bg", "Background", &s.theme_bg_input, |st| &mut st.theme_bg_input))
        .child(hex_field("hex-acc", "Accent", &s.theme_accent_input, |st| &mut st.theme_accent_input))
        .child(hex_field("hex-bull", "Bull Candle", &s.theme_bull_input, |st| &mut st.theme_bull_input))
        .child(hex_field("hex-bear", "Bear Candle", &s.theme_bear_input, |st| &mut st.theme_bear_input));

    modal_scrim(
        s,
        col()
            .w(600.0)
            .padding(16.0)
            .gap(12.0)
            .radius(t.corner_radius + 2.0)
            .fill(t.surface)
            .border(1.0, t.border_strong)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .center_y()
                    .child(
                        col()
                            .gap(2.0)
                            .child(text("Theme & Custom Colors").font(TextStyle::new(13.5, 700.0)).color(t.text))
                            .child(
                                text(format!("Active: {}", t.source_label))
                                    .font(TextStyle::new(10.0, 500.0).mono())
                                    .color(t.accent),
                            ),
                    )
                    .child(close_btn(t)),
            )
            .child(preset_row)
            .child(el().w_full().h(1.0).fill(t.border))
            .child(text("Accent Color").font(TextStyle::new(11.0, 700.0)).color(t.text_muted))
            .child(acc_row)
            .child(text("Candles & VRVP Palette").font(TextStyle::new(11.0, 700.0)).color(t.text_muted))
            .child(cp_row)
            .child(el().w_full().h(1.0).fill(t.border))
            .child(text("Custom Hex Overrides (#RRGGBB)").font(TextStyle::new(11.0, 700.0)).color(t.text_muted))
            .child(custom_hex_row)
            .child(
                row()
                    .w_full()
                    .justify_end()
                    .gap(8.0)
                    .child(preset_btn("Reset to Preset", t, |st| st.reset_theme_custom_colors()))
                    .child(
                        el()
                            .key("btn-apply-hex")
                            .h(28.0)
                            .px(12.0)
                            .center()
                            .radius(5.0)
                            .fill(t.accent)
                            .cursor(Cursor::Pointer)
                            .child(text("Apply Custom Hex").font(TextStyle::new(11.0, 700.0)).color(t.accent_fg))
                            .on_press(|st: &mut AppState| st.apply_custom_theme_hexes()),
                    ),
            ),
    )
}

fn commit_text_note(st: &mut AppState, tile_id: &str, point: omacharts_core::drawings::ChartPoint) {
    let body = st.text_note_input.text.trim().to_string();
    if !body.is_empty() {
        let mkey = st
            .workspace
            .tiles
            .iter()
            .find(|t| t.id == tile_id)
            .map(|t| t.market_key.clone())
            .unwrap_or_else(|| st.active_tile().market_key.clone());
        let now = chrono::Utc::now().timestamp();
        let drw = Drawing {
            id: format!("txt-{now}"),
            market_key: mkey,
            color: "#FACC15".into(),
            line_width: 1.4,
            line_style: LineStyleKind::Solid,
            locked: false,
            visible: true,
            label: None,
            geometry: DrawingGeometry::Text {
                point,
                text: body,
                font_size: 11.5,
            },
            updated_at: now,
            deleted: false,
        };
        st.push_drawing(tile_id, drw);
    }
    st.finish_drawing_placement();
    st.modal = ActiveModal::None;
}

fn commit_edit_text_note(st: &mut AppState, tile_id: &str, drawing_id: &str) {
    let body = st.text_note_input.text.trim().to_string();
    if !body.is_empty() {
        let updated = if let Some(rt) = st.runtimes.get_mut(tile_id)
            && let Some(pos) = rt.drawings.iter().position(|d| d.id == drawing_id)
        {
            rt.undo_stack.push(rt.drawings.clone());
            rt.redo_stack.clear();
            if let DrawingGeometry::Text { ref mut text, .. } = rt.drawings[pos].geometry {
                *text = body;
            }
            rt.drawings[pos].updated_at = chrono::Utc::now().timestamp();
            Some(rt.drawings[pos].clone())
        } else {
            None
        };
        if let Some(drw) = updated {
            let _ = st.db.upsert_drawing(&drw);
        }
    }
    st.modal = ActiveModal::None;
}

fn preset_btn(label: &'static str, t: &OmaTheme, f: impl Fn(&mut AppState) + 'static) -> El {
    el()
        .h(26.0)
        .px(9.0)
        .center()
        .radius(4.0)
        .fill(t.surface_alt)
        .hover_fill(t.elevated)
        .border(0.5, t.border_strong)
        .cursor(Cursor::Pointer)
        .child(text(label).font(TextStyle::new(10.5, 600.0)).color(t.text))
        .on_press(f)
}

fn close_btn(t: &OmaTheme) -> El {
    el()
        .size(24.0, 24.0)
        .center()
        .radius(4.0)
        .hover_fill(t.surface_alt)
        .cursor(Cursor::Pointer)
        .child(icon_close_sm(t.text_muted))
        .on_press(|st: &mut AppState| st.modal = ActiveModal::None)
}

fn modal_scrim(_s: &AppState, card: El) -> El {
    el()
        .key("modal-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(Color::BLACK.alpha(0.56))
        .center()
        .on_background_press(|st: &mut AppState| st.modal = ActiveModal::None)
        .child(
            card.continuous_corners()
                .shadow(16.0, 42.0, Color::BLACK.alpha(0.52))
                .on_background_press(|_: &mut AppState| {}),
        )
}

/// Global 26px TradingView-style bottom status bar: quick range zoom presets (`1D..ALL`),
/// live connection/venue badge, UTC clock, and scale indicators.
fn bottom_status_bar(s: &AppState) -> El {
    let t = &s.theme;
    let active = s.active_tile();
    let market = s.market_for_key(&active.market_key);
    let tf_sec = omacharts_core::types::parse_timeframe_seconds(&active.timeframe)
        .unwrap_or(900)
        .max(60) as f64;
    let ranges: &[(&str, Option<f64>)] = &[
        ("1D", Some(86_400.0)),
        ("5D", Some(5.0 * 86_400.0)),
        ("1M", Some(30.0 * 86_400.0)),
        ("3M", Some(90.0 * 86_400.0)),
        ("1Y", Some(365.0 * 86_400.0)),
        ("ALL", None),
    ];

    let mut range_row = row().gap(2.0).center_y();
    for &(lbl, secs_opt) in ranges {
        range_row = range_row.child(
            el()
                .key(format!("bot-range-{lbl}"))
                .h(20.0)
                .px(6.0)
                .center()
                .radius(4.0)
                .fill(Color::TRANSPARENT)
                .hover_fill(t.surface_alt)
                .cursor(Cursor::Pointer)
                .child(
                    text(lbl)
                        .font(TextStyle::new(10.0, 600.0).mono())
                        .color(t.text_muted),
                )
                .on_press_tx(move |st: &mut AppState, tx: &mut Tx| {
                    tx.instant();
                    let tid = st.workspace.active_tile_id.clone();
                    if let Some(rt) = st.runtimes.get_mut(&tid) {
                        let n = rt.candles.len();
                        if n >= 2 {
                            let plot_w = (rt.main_size[0] - 96.0).max(240.0) as f64;
                            let target_bars = match secs_opt {
                                Some(secs) => (secs / tf_sec).clamp(16.0, n as f64),
                                None => n as f64,
                            };
                            rt.bar_spacing = (plot_w / (target_bars + 4.0)).clamp(0.4, 80.0);
                            rt.right_offset = 4.0;
                            rt.auto_scale = true;
                            rt.manual_price_range = None;
                        }
                    }
                }),
        );
    }

    let utc_now = chrono::Utc::now().format("%H:%M:%S UTC").to_string();
    let live_lbl = if s.ws_connected { "LIVE" } else { "SYNC" };
    let live_col = if s.ws_connected { t.bull } else { t.warn };

    row()
        .key("bottom-status-bar")
        .w_full()
        .h(26.0)
        .px(10.0)
        .gap(10.0)
        .center_y()
        .fill(t.surface)
        .child(range_row)
        .child(spacer())
        .child(
            row()
                .gap(5.0)
                .center_y()
                .child(el().size(6.5, 6.5).radius(3.25).fill(live_col))
                .child(
                    text(format!("{live_lbl} · {}", market.provider.display_name()))
                        .font(TextStyle::new(9.5, 600.0).mono())
                        .color(t.text_muted),
                ),
        )
        .child(el().w(1.0).h(12.0).fill(t.border))
        .child(
            text(utc_now)
                .font(TextStyle::new(9.5, 600.0).mono())
                .color(t.text_dim),
        )
}

/// Global keyboard shortcuts matching TradingView + Omarchy conventions.
pub fn handle_key(st: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let handled = handle_key_inner(st, ev, tx);
    if handled {
        tx.instant();
    }
    handled
}

fn handle_key_inner(st: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let mods = ev.mods;
    match &ev.key {
        Key::Escape => {
            if st.drawing_popover != DrawingPopover::None {
                st.drawing_popover = DrawingPopover::None;
                return true;
            }
            if st.open_tool_flyout.is_some() {
                st.open_tool_flyout = None;
                return true;
            }
            if st.modal != ActiveModal::None {
                st.modal = ActiveModal::None;
                return true;
            }
            if !st.draft_points.is_empty() {
                st.draft_points.clear();
                st.draft_tile_id = None;
                return true;
            }
            if st.active_tool != DrawingTool::Cursor {
                st.active_tool = DrawingTool::Cursor;
                return true;
            }
            if st.selected_drawing_id.is_some() {
                st.selected_drawing_id = None;
                return true;
            }
            false
        }
        Key::Delete | Key::Backspace => {
            if st.modal == ActiveModal::None && st.selected_drawing_id.is_some() {
                st.delete_selected_drawing();
                return true;
            }
            false
        }
        Key::Text(s) => {
            let lower = s.to_ascii_lowercase();
            if mods.primary() {
                match lower.as_str() {
                    "k" => {
                        st.modal = ActiveModal::SymbolSearch;
                        st.search_input = TextEdit::default();
                        st.trigger_search();
                        tx.focus("input-symbol-search", false);
                        return true;
                    }
                    "d" => {
                        if st.modal == ActiveModal::None && st.selected_drawing_id.is_some() {
                            st.clone_selected_drawing();
                            return true;
                        }
                        return false;
                    }
                    "z" => {
                        st.undo_drawing();
                        return true;
                    }
                    "y" => {
                        st.redo_drawing();
                        return true;
                    }
                    _ => return false,
                }
            }
            if st.modal != ActiveModal::None {
                return false;
            }
            if mods.alt {
                match lower.as_str() {
                    "a" => {
                        st.open_alerts_modal(AlertModalTab::Create);
                        return true;
                    }
                    "t" => st.select_tool(DrawingTool::Trendline),
                    "h" => st.select_tool(DrawingTool::HLine),
                    "r" => st.select_tool(DrawingTool::Ray),
                    "v" => st.select_tool(DrawingTool::VLine),
                    "f" => st.select_tool(DrawingTool::Fib),
                    "b" => st.select_tool(DrawingTool::Rect),
                    "l" => st.select_tool(DrawingTool::LongPos),
                    "s" => st.select_tool(DrawingTool::ShortPos),
                    "p" => st.select_tool(DrawingTool::Frvp),
                    _ => return false,
                }
                return true;
            }
            match lower.as_str() {
                "/" => {
                    st.open_indicators_modal(None);
                    tx.focus("input-indicator-search", false);
                    true
                }
                "h" => {
                    let next = if st.active_tile().candle_style == CandleStyle::HeikinAshi {
                        CandleStyle::Candles
                    } else {
                        CandleStyle::HeikinAshi
                    };
                    st.set_candle_style(next);
                    true
                }
                "m" => {
                    st.magnet = match st.magnet {
                        MagnetMode::Off => MagnetMode::Weak,
                        MagnetMode::Weak => MagnetMode::Strong,
                        MagnetMode::Strong => MagnetMode::Off,
                    };
                    true
                }
                "l" => {
                    st.active_tile_mut().log_scale = !st.active_tile().log_scale;
                    st.save_workspace();
                    true
                }
                "a" => {
                    let tid = st.workspace.active_tile_id.clone();
                    if let Some(rt) = st.runtimes.get_mut(&tid) {
                        fit_tile_viewport(rt);
                    }
                    true
                }
                _ => false,
            }
        }
        _ => false,
    }
}
