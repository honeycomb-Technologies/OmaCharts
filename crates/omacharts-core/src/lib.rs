pub mod alerts;
pub mod db;
pub mod drawings;
pub mod indicators;
pub mod logos;
pub mod providers;
pub mod sync;
pub mod types;

#[cfg(test)]
mod tests {
    use crate::db::{OmaDb, WatchlistEntry};
    use crate::drawings::{Drawing, DrawingGeometry, LineStyleKind};
    use crate::indicators::math::{calc_ema, calc_rsi, calc_sma};
    use crate::indicators::vmc::compute_vmc_cipher_b;
    use crate::indicators::vrvp::{EffectiveVolumeSource, compute_volume_profile};
    use crate::indicators::{VmcConfig, VrvpVolumeSource};
    use crate::sync::{PairingPayload, sign_payload, verify_signature};
    use crate::types::{Candle, resample_candles, resolve_base_interval};

    fn sine_candles(n: usize) -> Vec<Candle> {
        (0..n)
            .map(|i| {
                let base = 100.0 + (i as f64 * 0.25).sin() * 10.0 + (i as f64 * 0.07).cos() * 4.0;
                let open = base;
                let close = base + (i as f64 * 0.5).sin() * 1.8;
                Candle {
                    time: 1_790_000_000 + i as i64 * 900,
                    open,
                    high: open.max(close) + 1.2,
                    low: open.min(close) - 1.2,
                    close,
                    volume: 1000.0 + (i % 7) as f64 * 250.0,
                    quote_volume: 100_000.0,
                    taker_buy_volume: if close >= open { 700.0 } else { 300.0 },
                    trades: 40,
                    global_volume: Some(5000.0 + (i % 5) as f64 * 500.0),
                }
            })
            .collect()
    }

    #[test]
    fn ema_and_rsi_match_tradingview() {
        let vals: Vec<Option<f64>> = [10.0, 12.0, 14.0, 16.0, 18.0, 20.0]
            .into_iter()
            .map(Some)
            .collect();
        assert_eq!(
            calc_sma(&vals, 3),
            vec![None, None, Some(12.0), Some(14.0), Some(16.0), Some(18.0)]
        );
        let ema3 = calc_ema(&vals, 3);
        assert_eq!(ema3[2], Some(12.0));
        assert_eq!(ema3[3], Some(14.0));
        assert_eq!(ema3[5], Some(18.0));

        let rising: Vec<f64> = (0..30).map(|i| 10.0 + i as f64).collect();
        assert_eq!(calc_rsi(&rising, 14)[29], Some(100.0));
    }

    #[test]
    fn vrvp_quantizes_and_computes_value_area() {
        use crate::indicators::VrvpRowsLayout;
        use crate::indicators::vrvp::compute_volume_profile_with_layout;

        let bars = sine_candles(160);
        let vp = compute_volume_profile(
            &bars,
            20,
            140,
            24,
            70.0,
            VrvpVolumeSource::Auto,
            0.01,
        )
        .expect("VRVP result");
        assert_eq!(vp.effective_source, EffectiveVolumeSource::Global);
        assert!(vp.vah_price >= vp.poc_price && vp.val_price <= vp.poc_price);
        let va_vol: f64 = vp
            .bins
            .iter()
            .filter(|b| b.in_value_area)
            .map(|b| b.total_volume)
            .sum();
        assert!(va_vol / vp.total_volume >= 0.70);

        // World-anchored pan stability: panning by 2 bars keeps exact bin_step and bin boundaries aligned
        let vp_panned = compute_volume_profile(
            &bars,
            22,
            142,
            24,
            70.0,
            VrvpVolumeSource::Auto,
            0.01,
        )
        .expect("Panned VRVP");
        assert!(
            (vp_panned.bin_step - vp.bin_step).abs() < 1e-9,
            "Small pan should preserve quantized bin_step: {} vs {}",
            vp.bin_step,
            vp_panned.bin_step
        );
        // Every overlapping bin boundary must land on an exact integer multiple of bin_step
        let rem = (vp_panned.min_price / vp_panned.bin_step).fract().abs();
        assert!(
            rem < 1e-6 || (1.0 - rem) < 1e-6,
            "grid_min must stay world-anchored to bin_step multiples"
        );

        // Ticks Per Row mode locks bin_step to exact ticks_per_row * tick_size
        let vp_ticks = compute_volume_profile_with_layout(
            &bars,
            20,
            140,
            VrvpRowsLayout::TicksPerRow,
            24,
            50,
            70.0,
            VrvpVolumeSource::Auto,
            0.01,
        )
        .expect("TicksPerRow VRVP");
        assert!((vp_ticks.bin_step - 0.50).abs() < 1e-9);

        // Tight intraday range with valid tick size respects tick floor (no sub-tick ghost bins)
        let tight_bars: Vec<Candle> = (0..60)
            .map(|i| Candle {
                time: 1_790_000_000 + i as i64 * 180,
                open: 0.05450 + (i as f64) * 0.000003,
                high: 0.05455 + (i as f64) * 0.000003,
                low: 0.05448 + (i as f64) * 0.000003,
                close: 0.05452 + (i as f64) * 0.000003,
                volume: 5000.0,
                quote_volume: 270.0,
                taker_buy_volume: 3000.0,
                trades: 10,
                global_volume: Some(15_000.0),
            })
            .collect();
        let vp_tight = compute_volume_profile(
            &tight_bars,
            0,
            tight_bars.len() - 1,
            24,
            70.0,
            VrvpVolumeSource::Auto,
            0.00001,
        )
        .expect("Tight VRVP");
        assert!(vp_tight.bin_step >= 0.00001 - 1e-12);
        assert!(vp_tight.bins.len() >= 18 && vp_tight.bins.len() <= 35);

        // Partial global_volume coverage (<80%) stays stably on Native without flipping/mixing
        let mut partial = sine_candles(50);
        for c in partial.iter_mut().take(25) {
            c.global_volume = None;
        }
        let vp_partial = compute_volume_profile(
            &partial,
            0,
            49,
            24,
            70.0,
            VrvpVolumeSource::Auto,
            0.01,
        )
        .expect("Partial global VRVP");
        assert_eq!(vp_partial.effective_source, EffectiveVolumeSource::Native);
    }

    #[test]
    fn legacy_workspace_migrates_forced_240_vrvp_to_tv_default_24() {
        let db = OmaDb::open_in_memory().expect("in-memory db");
        // Simulate a saved v0.1.6 workspace JSON with forced row_count=240 and no rows_v4
        let mut ws = crate::db::WorkspaceState::default();
        ws.indicators.vrvp.row_count = 240;
        ws.indicators.vrvp.rows_v2 = true;
        ws.indicators.vrvp.rows_v3 = false;
        ws.indicators.vrvp.rows_v4 = false;
        ws.indicators.show_countdown = false;
        let mut val = serde_json::to_value(&ws).expect("to_value");
        val["indicators"]["vrvp"].as_object_mut().unwrap().remove("rows_v3");
        val["indicators"]["vrvp"].as_object_mut().unwrap().remove("rows_v4");
        db.set_kv("workspace", &val.to_string()).expect("save legacy");

        let loaded = db.load_workspace().expect("load migrated");
        assert_eq!(loaded.indicators.vrvp.row_count, 24);
        assert!(loaded.indicators.vrvp.rows_v3);
        assert!(loaded.indicators.vrvp.rows_v4);
        assert!(loaded.indicators.show_countdown);

        // Custom user row count (e.g. 48) must be preserved across rows_v4 migration
        let mut custom = crate::db::WorkspaceState::default();
        custom.indicators.vrvp.row_count = 48;
        custom.indicators.vrvp.rows_v4 = false;
        db.save_workspace(&custom).expect("save custom");
        let loaded_custom = db.load_workspace().expect("load custom");
        assert_eq!(loaded_custom.indicators.vrvp.row_count, 48);
        assert!(loaded_custom.indicators.vrvp.rows_v4);
    }

    #[test]
    fn bar_alignment_and_next_close_work_for_native_and_custom_timeframes() {
        use crate::types::{align_bar_open, next_bar_close};
        let t = 1_795_991_283; // Sun 2026-11-29 22:28:03 UTC
        for (tf, expect_step) in [
            ("1m", 60),
            ("2m", 120),
            ("3m", 180),
            ("7m", 420),
            ("15m", 900),
            ("45m", 2700),
            ("1h", 3600),
            ("3h", 10_800),
            ("4h", 14_400),
            ("1d", 86_400),
            ("5d", 432_000),
            ("1w", 604_800),
        ] {
            let open = align_bar_open(t, tf).expect(tf);
            let close = next_bar_close(t, tf).expect(tf);
            assert_eq!(close - open, expect_step, "step mismatch for {tf}");
            assert!(open <= t && t < close, "now must lie inside [open, close) for {tf}");
        }
        // Monthly calendar alignment: 2026-11-29 -> closes 2026-12-01 00:00:00 UTC
        let m_open = align_bar_open(t, "1M").expect("1M open");
        let m_close = next_bar_close(t, "1M").expect("1M close");
        assert!(m_open <= t && t < m_close);
        assert_eq!(m_close - m_open, 30 * 86_400);
    }

    #[test]
    fn vmc_cipher_b_produces_waves_and_signals() {
        let bars = sine_candles(220);
        let res = compute_vmc_cipher_b(&bars, &VmcConfig::default());
        assert_eq!(res.bars.len(), 220);
        assert!(res.bars[219].wt1.is_some());
        assert!(res.bars[219].wt2.is_some());
        assert!(res.bars[219].rsi_mfi.is_some());
        assert!(!res.signals.is_empty());
    }

    #[test]
    fn custom_timeframes_resample_cleanly() {
        assert_eq!(resolve_base_interval("10m"), ("5m", 2));
        assert_eq!(resolve_base_interval("45m"), ("15m", 3));
        assert_eq!(resolve_base_interval("3m"), ("3m", 1));

        let bars1m = vec![
            Candle {
                time: 600,
                open: 10.0,
                high: 12.0,
                low: 9.0,
                close: 11.0,
                volume: 100.0,
                quote_volume: 1100.0,
                taker_buy_volume: 60.0,
                trades: 5,
                global_volume: Some(500.0),
            },
            Candle {
                time: 660,
                open: 11.0,
                high: 14.0,
                low: 10.5,
                close: 13.0,
                volume: 200.0,
                quote_volume: 2600.0,
                taker_buy_volume: 140.0,
                trades: 8,
                global_volume: Some(700.0),
            },
        ];
        let bars2m = resample_candles(&bars1m, "2m");
        assert_eq!(bars2m.len(), 1);
        assert_eq!(bars2m[0].open, 10.0);
        assert_eq!(bars2m[0].high, 14.0);
        assert_eq!(bars2m[0].low, 9.0);
        assert_eq!(bars2m[0].close, 13.0);
        assert_eq!(bars2m[0].volume, 300.0);
        assert_eq!(bars2m[0].global_volume, Some(1200.0));
    }

    #[test]
    fn sqlite_roundtrip_and_sync_delta_merge() {
        let mut db_a = OmaDb::open_in_memory().expect("db_a");
        let db_b = OmaDb::open_in_memory().expect("db_b");

        let d = Drawing {
            id: "d-1".into(),
            market_key: "strike:ADA-USD".into(),
            color: "#38BDF8".into(),
            line_width: 2.0,
            line_style: LineStyleKind::Solid,
            locked: false,
            visible: true,
            label: Some("Support".into()),
            geometry: DrawingGeometry::HLine { price: 0.145 },
            updated_at: 2_000_000_000,
            deleted: false,
        };
        db_a.upsert_drawing(&d).expect("save drawing");
        db_a.upsert_watchlist_entry(&WatchlistEntry {
            list_name: "widget".into(),
            market_key: "yahoo:NVDA".into(),
            position: 9,
            updated_at: 2_000_000_000,
            deleted: false,
        })
        .expect("save wl");

        let candles = sine_candles(25);
        db_a.cache_candles("strike:ADA-USD", "15m", &candles)
            .expect("cache");
        let cached = db_a
            .load_cached_candles("strike:ADA-USD", "15m", 50)
            .expect("load cache");
        assert_eq!(cached.len(), 25);

        // Sync delta from A -> B
        let delta = db_a.export_sync_delta(0).expect("export");
        db_b.apply_sync_delta(&delta).expect("apply");
        let synced = db_b.load_drawings("strike:ADA-USD").expect("load B");
        assert_eq!(synced.len(), 1);
        assert_eq!(synced[0].id, "d-1");

        // Pairing QR URI + HMAC verification
        let pair = PairingPayload {
            app: "omacharts".into(),
            host: "100.64.1.2".into(),
            port: 19417,
            token: "secret123".into(),
            device_name: "Omarchy".into(),
        };
        let uri = pair.to_qr_uri();
        let parsed = PairingPayload::from_qr_uri(&uri).expect("parse QR");
        assert_eq!(parsed.host, "100.64.1.2");
        assert_eq!(parsed.port, 19417);
        let sig = sign_payload(&parsed.token, b"hello");
        assert!(verify_signature(&parsed.token, b"hello", &sig));
        assert!(!verify_signature("wrong", b"hello", &sig));
    }

    #[tokio::test]
    async fn live_http_sync_server_merges_drawings_and_widget_tokens() {
        use crate::sync::{spawn_sync_server, sync_with_peer};
        use std::net::SocketAddr;

        let dir = std::env::temp_dir().join(format!(
            "omacharts-sync-test-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(1)
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let server_db_path = dir.join("desktop.db");
        let client_db_path = dir.join("android.db");

        // Desktop DB has a trendline drawing
        let desktop_db = OmaDb::open(&server_db_path).expect("desktop db");
        desktop_db
            .upsert_drawing(&Drawing {
                id: "desk-hline-1".into(),
                market_key: "strike:NIGHT-USD".into(),
                color: "#EF4444".into(),
                line_width: 2.0,
                line_style: LineStyleKind::Solid,
                locked: false,
                visible: true,
                label: Some("POC".into()),
                geometry: DrawingGeometry::HLine { price: 0.05655 },
                updated_at: 2_000_000_010,
                deleted: false,
            })
            .expect("desktop drawing");

        // Android DB adds a widget token
        let mobile_db = OmaDb::open(&client_db_path).expect("mobile db");
        mobile_db
            .upsert_watchlist_entry(&WatchlistEntry {
                list_name: "widget".into(),
                market_key: "yahoo:NVDA".into(),
                position: 5,
                updated_at: 2_000_000_020,
                deleted: false,
            })
            .expect("mobile widget token");

        let token = "test-hmac-secret-999".to_string();
        let bind: SocketAddr = ([127, 0, 0, 1], 0).into();
        let addr = spawn_sync_server(server_db_path.clone(), token.clone(), bind)
            .await
            .expect("bind sync server");

        let pairing = PairingPayload {
            app: "omacharts".into(),
            host: "127.0.0.1".into(),
            port: addr.port(),
            token,
            device_name: "TestDesktop".into(),
        };
        let client = reqwest::Client::new();

        // 1. Valid HMAC sync merges bidirectionally!
        let server_ts = sync_with_peer(&client, &pairing, &mobile_db, 0)
            .await
            .expect("sync ok");
        assert!(server_ts > 0);

        let mobile_drawings = mobile_db
            .load_drawings("strike:NIGHT-USD")
            .expect("mobile drawings");
        assert_eq!(mobile_drawings.len(), 1);
        assert_eq!(mobile_drawings[0].id, "desk-hline-1");

        let desktop_widget = desktop_db.load_watchlist("widget").expect("desktop widget");
        assert!(desktop_widget.iter().any(|w| w.market_key == "yahoo:NVDA"));

        // 2. Wrong token is rejected with 401!
        let bad = PairingPayload {
            token: "forged-token".into(),
            ..pairing
        };
        assert!(sync_with_peer(&client, &bad, &mobile_db, 0).await.is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn heikin_ashi_and_theme_config_work_cleanly() {
        use crate::db::{ThemeConfig, ThemePreset};
        use crate::types::{CandleStyle, compute_heikin_ashi};

        let raw = vec![
            Candle {
                time: 1000,
                open: 10.0,
                high: 14.0,
                low: 8.0,
                close: 12.0,
                volume: 500.0,
                quote_volume: 6000.0,
                taker_buy_volume: 300.0,
                trades: 10,
                global_volume: Some(1500.0),
            },
            Candle {
                time: 1900,
                open: 12.0,
                high: 16.0,
                low: 11.0,
                close: 15.0,
                volume: 800.0,
                quote_volume: 12000.0,
                taker_buy_volume: 600.0,
                trades: 15,
                global_volume: Some(2200.0),
            },
        ];
        let ha = compute_heikin_ashi(&raw);
        assert_eq!(ha.len(), 2);
        // Bar 0: ha_close = (10+14+8+12)/4 = 11.0, ha_open = (10+12)/2 = 11.0
        assert!((ha[0].close - 11.0).abs() < 1e-9);
        assert!((ha[0].open - 11.0).abs() < 1e-9);
        assert!((ha[0].high - 14.0).abs() < 1e-9);
        assert!((ha[0].low - 8.0).abs() < 1e-9);
        // Bar 1: ha_close = (12+16+11+15)/4 = 13.5, ha_open = (11+11)/2 = 11.0
        assert!((ha[1].close - 13.5).abs() < 1e-9);
        assert!((ha[1].open - 11.0).abs() < 1e-9);
        assert!((ha[1].high - 16.0).abs() < 1e-9);
        assert!((ha[1].low - 11.0).abs() < 1e-9);
        assert_eq!(ha[1].global_volume, Some(2200.0));

        // Theme + CandleStyle persistence in SQLite
        let db = OmaDb::open_in_memory().expect("db");
        let mut ws = db.load_workspace().expect("ws");
        ws.theme = ThemeConfig {
            preset: ThemePreset::LavenderPlum,
            custom_accent: Some("#C084FC".into()),
            ..ThemeConfig::default()
        };
        ws.tiles[0].candle_style = CandleStyle::HeikinAshi;
        ws.updated_at = 2_000_000_050;
        db.save_workspace(&ws).expect("save");
        let loaded = db.load_workspace().expect("reload");
        assert_eq!(loaded.theme.preset, ThemePreset::LavenderPlum);
        assert_eq!(loaded.theme.custom_accent.as_deref(), Some("#C084FC"));
        assert_eq!(loaded.tiles[0].candle_style, CandleStyle::HeikinAshi);
    }

    #[test]
    fn all_tradingview_indicators_compute_cleanly() {
        use crate::indicators::extras::*;
        use crate::indicators::*;

        let bars = sine_candles(180);

        let bb = compute_bollinger(&bars, &BollingerConfig::default());
        let i = bars.len() - 1;
        assert!(bb.upper[i].unwrap() > bb.basis[i].unwrap());
        assert!(bb.basis[i].unwrap() > bb.lower[i].unwrap());

        let vwap = compute_vwap(&bars, &VwapConfig::default());
        assert!(vwap.vwap[i].unwrap() > 0.0);
        assert!(vwap.upper_1[i].unwrap() >= vwap.vwap[i].unwrap());

        let st = compute_supertrend(&bars, &SupertrendConfig::default());
        assert!(st.line[i].is_some());

        let ichi = compute_ichimoku(&bars, &IchimokuConfig::default());
        assert!(ichi.tenkan[i].is_some());
        assert!(ichi.kijun[i].is_some());
        assert_eq!(ichi.span_a.len(), bars.len() + ichi.displacement);
        assert!(ichi.span_a[bars.len()].is_some());

        let psar = compute_psar(&bars, &PsarConfig::default());
        assert!(psar[i].is_some());

        let kc = compute_keltner(&bars, &KeltnerConfig::default());
        assert!(kc.upper[i].unwrap() > kc.lower[i].unwrap());

        let rsi_p = compute_rsi_pane(&bars, &RsiPaneConfig::default());
        let r_val = rsi_p.rsi[i].unwrap();
        assert!((0.0..=100.0).contains(&r_val));
        assert!(rsi_p.ma[i].is_some());

        let macd = compute_macd(&bars, &MacdConfig::default());
        assert!(macd.macd[i].is_some() && macd.signal[i].is_some() && macd.hist[i].is_some());

        let srsi = compute_stoch_rsi_pane(&bars, &StochRsiPaneConfig::default());
        assert!(srsi.k[i].is_some() && srsi.d[i].is_some());

        let sqz = compute_squeeze(&bars, &SqueezeConfig::default());
        assert!(sqz.val[i].is_some());

        let atr = compute_atr_pane(&bars, &AtrConfig::default());
        assert!(atr[i].unwrap() > 0.0);

        let adx = compute_adx(&bars, &AdxConfig::default());
        assert!(adx.adx[i].unwrap() >= 0.0 && adx.di_plus[i].is_some() && adx.di_minus[i].is_some());

        let cvd = compute_cvd(&bars);
        assert!(cvd.cvd[i].is_some());

        // Legacy IndicatorConfig JSON without new fields still deserializes seamlessly
        let legacy_json = r##"{"emas":[],"vrvp":{"enabled":true,"row_count":24,"value_area_pct":70.0,"width_pct":24.0,"right_side":true,"mode":"up-down","volume_source":"auto","show_poc":true,"show_value_area_lines":false,"show_labels":true,"opacity":0.62,"up_color":"#26A69A","down_color":"#EF5350","poc_color":"#EF4444","va_color":"#C084FC"},"vmc":{"enabled":true,"wt_channel_len":9,"wt_average_len":12,"wt_ma_len":3,"ob_level1":53.0,"ob_level2":60.0,"ob_level3":100.0,"os_level1":-53.0,"os_level2":-60.0,"os_level3":-75.0,"show_wt":true,"show_vwap":true,"show_mfi":true,"show_mfi_bar":true,"mfi_period":60,"mfi_multiplier":150.0,"mfi_pos_y":2.5,"show_rsi":true,"rsi_len":14,"show_stoch":true,"stoch_rsi_len":14,"stoch_len":14,"stoch_smooth_k":3,"stoch_smooth_d":3,"show_wt_divs":true,"show_wt_add_divs":true,"show_wt_hidden_divs":false,"show_rsi_divs":true,"show_gold_buy":true,"wt_div_ob":45.0,"wt_div_os":-65.0,"wt_div_ob_add":15.0,"wt_div_os_add":-40.0,"rsi_div_ob":60.0,"rsi_div_os":30.0},"show_volume_bars":true,"show_ema_axis_labels":true}"##;
        let parsed: IndicatorConfig = serde_json::from_str(legacy_json).expect("legacy json ok");
        assert!(!parsed.bollinger.enabled);
        assert!(!parsed.macd.enabled);
    }
}
