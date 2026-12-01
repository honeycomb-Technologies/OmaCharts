use crate::indicators::math::{
    calc_ema, calc_rsi, calc_sma, calc_stoch_rsi, calc_stoch_rsi_from_rsi,
};
use crate::indicators::VmcConfig;
use crate::types::Candle;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DivSource {
    Wt,
    Rsi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DivKind {
    Bull,
    Bear,
    HiddenBull,
    HiddenBear,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VmcDivergence {
    pub source: DivSource,
    pub kind: DivKind,
    pub primary: bool,
    pub start_index: usize,
    pub end_index: usize,
    pub start_time: i64,
    pub end_time: i64,
    pub start_osc: f64,
    pub end_osc: f64,
    pub start_price: f64,
    pub end_price: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VmcSignalKind {
    SmallBull,
    SmallBear,
    BigBuy,
    BigSell,
    DivBullDot,
    DivBearDot,
    GoldBuy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VmcSignal {
    pub index: usize,
    pub time: i64,
    pub wt2: f64,
    pub price: f64,
    pub kind: VmcSignalKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VmcBar {
    pub time: i64,
    pub wt1: Option<f64>,
    pub wt2: Option<f64>,
    pub wt_vwap: Option<f64>,
    pub rsi_mfi: Option<f64>,
    pub rsi: Option<f64>,
    pub stoch_k: Option<f64>,
    pub stoch_d: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VmcResult {
    pub bars: Vec<VmcBar>,
    pub divergences: Vec<VmcDivergence>,
    pub signals: Vec<VmcSignal>,
}

fn is_top_fractal(src: &[Option<f64>], i: usize) -> bool {
    if i < 2 || i + 2 >= src.len() {
        return false;
    }
    match (src[i - 2], src[i - 1], src[i], src[i + 1], src[i + 2]) {
        (Some(l2), Some(l1), Some(c), Some(r1), Some(r2)) => l2 < c && l1 < c && r1 < c && r2 < c,
        _ => false,
    }
}

fn is_bot_fractal(src: &[Option<f64>], i: usize) -> bool {
    if i < 2 || i + 2 >= src.len() {
        return false;
    }
    match (src[i - 2], src[i - 1], src[i], src[i + 1], src[i + 2]) {
        (Some(l2), Some(l1), Some(c), Some(r1), Some(r2)) => l2 > c && l1 > c && r1 > c && r2 > c,
        _ => false,
    }
}

struct Fractal {
    index: usize,
    time: i64,
    osc: f64,
    price: f64,
}

#[allow(clippy::too_many_arguments)]
fn scan_divs(
    candles: &[Candle],
    osc: &[Option<f64>],
    source: DivSource,
    top_limit: f64,
    bot_limit: f64,
    primary: bool,
    include_hidden: bool,
    max_span: usize,
) -> Vec<VmcDivergence> {
    let mut out = Vec::new();
    let mut prev_top: Option<Fractal> = None;
    let mut prev_bot: Option<Fractal> = None;

    for i in 2..candles.len().saturating_sub(2) {
        let Some(val) = osc[i] else { continue };

        if is_top_fractal(osc, i) && val >= top_limit {
            let cur = Fractal {
                index: i,
                time: candles[i].time,
                osc: val,
                price: candles[i].high,
            };
            if let Some(p) = &prev_top
                && cur.index - p.index <= max_span
            {
                if cur.price > p.price && cur.osc < p.osc {
                    out.push(VmcDivergence {
                        source,
                        kind: DivKind::Bear,
                        primary,
                        start_index: p.index,
                        end_index: cur.index,
                        start_time: p.time,
                        end_time: cur.time,
                        start_osc: p.osc,
                        end_osc: cur.osc,
                        start_price: p.price,
                        end_price: cur.price,
                    });
                } else if include_hidden && cur.price < p.price && cur.osc > p.osc {
                    out.push(VmcDivergence {
                        source,
                        kind: DivKind::HiddenBear,
                        primary,
                        start_index: p.index,
                        end_index: cur.index,
                        start_time: p.time,
                        end_time: cur.time,
                        start_osc: p.osc,
                        end_osc: cur.osc,
                        start_price: p.price,
                        end_price: cur.price,
                    });
                }
            }
            prev_top = Some(cur);
        }

        if is_bot_fractal(osc, i) && val <= bot_limit {
            let cur = Fractal {
                index: i,
                time: candles[i].time,
                osc: val,
                price: candles[i].low,
            };
            if let Some(p) = &prev_bot
                && cur.index - p.index <= max_span
            {
                if cur.price < p.price && cur.osc > p.osc {
                    out.push(VmcDivergence {
                        source,
                        kind: DivKind::Bull,
                        primary,
                        start_index: p.index,
                        end_index: cur.index,
                        start_time: p.time,
                        end_time: cur.time,
                        start_osc: p.osc,
                        end_osc: cur.osc,
                        start_price: p.price,
                        end_price: cur.price,
                    });
                } else if include_hidden && cur.price > p.price && cur.osc < p.osc {
                    out.push(VmcDivergence {
                        source,
                        kind: DivKind::HiddenBull,
                        primary,
                        start_index: p.index,
                        end_index: cur.index,
                        start_time: p.time,
                        end_time: cur.time,
                        start_osc: p.osc,
                        end_osc: cur.osc,
                        start_price: p.price,
                        end_price: cur.price,
                    });
                }
            }
            prev_bot = Some(cur);
        }
    }

    out
}

/// Exact TradingView `VMC Cipher_B_Divergences` computation.
pub fn compute_vmc_cipher_b(candles: &[Candle], cfg: &VmcConfig) -> VmcResult {
    let n = candles.len();
    if n == 0 {
        return VmcResult::default();
    }

    // 1. WaveTrend
    let hlc3: Vec<Option<f64>> = candles
        .iter()
        .map(|c| Some((c.high + c.low + c.close) / 3.0))
        .collect();
    let esa = calc_ema(&hlc3, cfg.wt_channel_len);
    let abs_diff: Vec<Option<f64>> = hlc3
        .iter()
        .zip(&esa)
        .map(|(v, e)| match (v, e) {
            (Some(x), Some(y)) => Some((x - y).abs()),
            _ => None,
        })
        .collect();
    let de = calc_ema(&abs_diff, cfg.wt_channel_len);
    let ci: Vec<Option<f64>> = hlc3
        .iter()
        .zip(&esa)
        .zip(&de)
        .map(|((v, e), d)| match (v, e, d) {
            (Some(x), Some(y), Some(z)) => {
                if *z == 0.0 {
                    Some(0.0)
                } else {
                    Some((x - y) / (0.015 * z))
                }
            }
            _ => None,
        })
        .collect();
    let wt1 = calc_ema(&ci, cfg.wt_average_len);
    let wt2 = calc_sma(&wt1, cfg.wt_ma_len);
    let wt_vwap: Vec<Option<f64>> = wt1
        .iter()
        .zip(&wt2)
        .map(|(a, b)| match (a, b) {
            (Some(x), Some(y)) => Some(x - y),
            _ => None,
        })
        .collect();

    // 2. RSI + MFI cloud
    let raw_mfi: Vec<Option<f64>> = candles
        .iter()
        .map(|c| {
            let range = c.high - c.low;
            if range <= 1e-12 {
                Some(0.0)
            } else {
                Some(((c.close - c.open) / range) * cfg.mfi_multiplier)
            }
        })
        .collect();
    let rsi_mfi: Vec<Option<f64>> = calc_sma(&raw_mfi, cfg.mfi_period)
        .into_iter()
        .map(|v| v.map(|x| x - cfg.mfi_pos_y))
        .collect();

    // 3. Wilder RSI & Stoch RSI (reuse RSI when periods match to avoid redundant pass)
    let closes: Vec<f64> = candles.iter().map(|c| c.close).collect();
    let rsi = calc_rsi(&closes, cfg.rsi_len);
    let (stoch_k, stoch_d) = if cfg.rsi_len == cfg.stoch_rsi_len {
        calc_stoch_rsi_from_rsi(&rsi, cfg.stoch_len, cfg.stoch_smooth_k, cfg.stoch_smooth_d)
    } else {
        calc_stoch_rsi(
            &closes,
            cfg.stoch_rsi_len,
            cfg.stoch_len,
            cfg.stoch_smooth_k,
            cfg.stoch_smooth_d,
        )
    };

    // 4. Divergences
    let mut divergences = Vec::new();
    let mut seen = HashSet::new();
    let mut push_unique = |items: Vec<VmcDivergence>| {
        for d in items {
            let key = (d.source as u8, d.kind as u8, d.start_index, d.end_index);
            if seen.insert(key) {
                divergences.push(d);
            }
        }
    };

    if cfg.show_wt_divs {
        push_unique(scan_divs(
            candles,
            &wt2,
            DivSource::Wt,
            cfg.wt_div_ob,
            cfg.wt_div_os,
            true,
            cfg.show_wt_hidden_divs,
            100,
        ));
        if cfg.show_wt_add_divs {
            push_unique(scan_divs(
                candles,
                &wt2,
                DivSource::Wt,
                cfg.wt_div_ob_add,
                cfg.wt_div_os_add,
                false,
                false,
                75,
            ));
        }
    }
    if cfg.show_rsi_divs {
        push_unique(scan_divs(
            candles,
            &rsi,
            DivSource::Rsi,
            cfg.rsi_div_ob,
            cfg.rsi_div_os,
            true,
            false,
            100,
        ));
    }

    let mut bull_div_end: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut bear_div_end: HashMap<usize, Vec<usize>> = HashMap::new();
    for (idx, d) in divergences.iter().enumerate() {
        match d.kind {
            DivKind::Bull => bull_div_end.entry(d.end_index).or_default().push(idx),
            DivKind::Bear => bear_div_end.entry(d.end_index).or_default().push(idx),
            _ => {}
        }
    }

    // 5. Crosses & top/bottom markers
    let mut signals = Vec::new();
    for i in 1..n {
        if let Some(cur2) = wt2[i] {
            if bull_div_end.contains_key(&i) {
                signals.push(VmcSignal {
                    index: i,
                    time: candles[i].time,
                    wt2: cur2,
                    price: candles[i].low,
                    kind: VmcSignalKind::DivBullDot,
                });
            }
            if bear_div_end.contains_key(&i) {
                signals.push(VmcSignal {
                    index: i,
                    time: candles[i].time,
                    wt2: cur2,
                    price: candles[i].high,
                    kind: VmcSignalKind::DivBearDot,
                });
            }
        }

        let (Some(p1), Some(p2), Some(c1), Some(c2)) = (wt1[i - 1], wt2[i - 1], wt1[i], wt2[i])
        else {
            continue;
        };

        if p1 <= p2 && c1 > c2 {
            signals.push(VmcSignal {
                index: i,
                time: candles[i].time,
                wt2: c2,
                price: candles[i].low,
                kind: if c2 <= cfg.os_level1 {
                    VmcSignalKind::BigBuy
                } else {
                    VmcSignalKind::SmallBull
                },
            });
        } else if p1 >= p2 && c1 < c2 {
            signals.push(VmcSignal {
                index: i,
                time: candles[i].time,
                wt2: c2,
                price: candles[i].high,
                kind: if c2 >= cfg.ob_level1 {
                    VmcSignalKind::BigSell
                } else {
                    VmcSignalKind::SmallBear
                },
            });
        }

        if cfg.show_gold_buy
            && let (Some(div_indices), Some(r)) = (bull_div_end.get(&i), rsi[i])
            && r < 30.0
        {
            for &di in div_indices {
                let d = &divergences[di];
                if d.source == DivSource::Wt
                    && d.start_osc <= cfg.os_level3
                    && c2 > cfg.os_level3
                    && d.start_osc - c2 <= -5.0
                {
                    signals.push(VmcSignal {
                        index: i,
                        time: candles[i].time,
                        wt2: c2,
                        price: candles[i].low,
                        kind: VmcSignalKind::GoldBuy,
                    });
                    break;
                }
            }
        }
    }

    let bars = (0..n)
        .map(|i| VmcBar {
            time: candles[i].time,
            wt1: wt1[i],
            wt2: wt2[i],
            wt_vwap: wt_vwap[i],
            rsi_mfi: rsi_mfi[i],
            rsi: rsi[i],
            stoch_k: stoch_k[i],
            stoch_d: stoch_d[i],
        })
        .collect();

    VmcResult {
        bars,
        divergences,
        signals,
    }
}
