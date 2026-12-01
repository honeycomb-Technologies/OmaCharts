use crate::indicators::{EmaConfig, PriceSource};
use crate::types::Candle;
use std::collections::VecDeque;

pub fn extract_source(c: &Candle, src: PriceSource) -> f64 {
    match src {
        PriceSource::Close => c.close,
        PriceSource::Open => c.open,
        PriceSource::Hlc3 => (c.high + c.low + c.close) / 3.0,
        PriceSource::Ohlc4 => (c.open + c.high + c.low + c.close) / 4.0,
    }
}

pub fn calc_sma(values: &[Option<f64>], period: usize) -> Vec<Option<f64>> {
    let n = values.len();
    let mut out = vec![None; n];
    if period == 0 || n == 0 {
        return out;
    }
    if period == 1 {
        return values
            .iter()
            .map(|v| v.filter(|x| x.is_finite()))
            .collect();
    }

    let mut sum = 0.0;
    let mut count = 0usize;
    for i in 0..n {
        match values[i].filter(|x| x.is_finite()) {
            Some(v) => {
                sum += v;
                count += 1;
            }
            None => {
                sum = 0.0;
                count = 0;
                continue;
            }
        }
        if count > period {
            if let Some(drop) = values[i - period].filter(|x| x.is_finite()) {
                sum -= drop;
            }
            count = period;
        }
        if count == period {
            out[i] = Some(sum / period as f64);
        }
    }
    out
}

/// TradingView-exact `ta.ema`: seeds first value with SMA of first `period` valid samples.
pub fn calc_ema(values: &[Option<f64>], period: usize) -> Vec<Option<f64>> {
    let n = values.len();
    let mut out = vec![None; n];
    if period == 0 || n == 0 {
        return out;
    }
    let alpha = 2.0 / (period as f64 + 1.0);
    let mut seed_sum = 0.0;
    let mut seed_count = 0usize;
    let mut prev: Option<f64> = None;

    for i in 0..n {
        let Some(v) = values[i].filter(|x| x.is_finite()) else {
            out[i] = prev;
            continue;
        };
        match prev {
            None => {
                seed_sum += v;
                seed_count += 1;
                if seed_count == period {
                    let seed = seed_sum / period as f64;
                    prev = Some(seed);
                    out[i] = Some(seed);
                }
            }
            Some(p) => {
                let next = alpha * v + (1.0 - alpha) * p;
                prev = Some(next);
                out[i] = Some(next);
            }
        }
    }
    out
}

/// Wilder's RMA (`ta.rma`, alpha = 1 / period).
pub fn calc_rma(values: &[Option<f64>], period: usize) -> Vec<Option<f64>> {
    let n = values.len();
    let mut out = vec![None; n];
    if period == 0 || n == 0 {
        return out;
    }
    let alpha = 1.0 / period as f64;
    let mut seed_sum = 0.0;
    let mut seed_count = 0usize;
    let mut prev: Option<f64> = None;

    for i in 0..n {
        let Some(v) = values[i].filter(|x| x.is_finite()) else {
            continue;
        };
        match prev {
            None => {
                seed_sum += v;
                seed_count += 1;
                if seed_count == period {
                    let seed = seed_sum / period as f64;
                    prev = Some(seed);
                    out[i] = Some(seed);
                }
            }
            Some(p) => {
                let next = alpha * v + (1.0 - alpha) * p;
                prev = Some(next);
                out[i] = Some(next);
            }
        }
    }
    out
}

/// TradingView-exact Wilder RSI (`ta.rsi`).
pub fn calc_rsi(closes: &[f64], period: usize) -> Vec<Option<f64>> {
    let n = closes.len();
    let mut out = vec![None; n];
    if n < 2 || period == 0 {
        return out;
    }
    let mut gains = vec![None; n];
    let mut losses = vec![None; n];
    for i in 1..n {
        let diff = closes[i] - closes[i - 1];
        gains[i] = Some(if diff > 0.0 { diff } else { 0.0 });
        losses[i] = Some(if diff < 0.0 { -diff } else { 0.0 });
    }
    let avg_g = calc_rma(&gains, period);
    let avg_l = calc_rma(&losses, period);
    for i in 0..n {
        if let (Some(g), Some(l)) = (avg_g[i], avg_l[i]) {
            out[i] = Some(if l == 0.0 {
                if g == 0.0 { 50.0 } else { 100.0 }
            } else {
                100.0 - 100.0 / (1.0 + g / l)
            });
        }
    }
    out
}

pub fn calc_stoch_rsi_from_rsi(
    rsi: &[Option<f64>],
    stoch_len: usize,
    smooth_k: usize,
    smooth_d: usize,
) -> (Vec<Option<f64>>, Vec<Option<f64>>) {
    let n = rsi.len();
    if stoch_len == 0 || n == 0 {
        return (vec![None; n], vec![None; n]);
    }
    let mut raw = vec![None; n];
    let mut max_dq: VecDeque<(usize, f64)> = VecDeque::with_capacity(stoch_len);
    let mut min_dq: VecDeque<(usize, f64)> = VecDeque::with_capacity(stoch_len);
    let mut valid_streak = 0usize;

    for i in 0..n {
        let Some(cur) = rsi[i].filter(|x| x.is_finite()) else {
            max_dq.clear();
            min_dq.clear();
            valid_streak = 0;
            continue;
        };
        valid_streak += 1;
        let window_start = i.saturating_add(1).saturating_sub(stoch_len);
        while let Some(&(idx, _)) = max_dq.front() {
            if idx < window_start {
                max_dq.pop_front();
            } else {
                break;
            }
        }
        while let Some(&(_, v)) = max_dq.back() {
            if v <= cur {
                max_dq.pop_back();
            } else {
                break;
            }
        }
        max_dq.push_back((i, cur));

        while let Some(&(idx, _)) = min_dq.front() {
            if idx < window_start {
                min_dq.pop_front();
            } else {
                break;
            }
        }
        while let Some(&(_, v)) = min_dq.back() {
            if v >= cur {
                min_dq.pop_back();
            } else {
                break;
            }
        }
        min_dq.push_back((i, cur));

        if valid_streak >= stoch_len {
            let hi = max_dq.front().map(|&(_, v)| v).unwrap_or(cur);
            let lo = min_dq.front().map(|&(_, v)| v).unwrap_or(cur);
            let span = hi - lo;
            raw[i] = Some(if span == 0.0 {
                50.0
            } else {
                ((cur - lo) / span) * 100.0
            });
        }
    }
    let k = calc_sma(&raw, smooth_k);
    let d = calc_sma(&k, smooth_d);
    (k, d)
}

pub fn calc_stoch_rsi(
    closes: &[f64],
    rsi_len: usize,
    stoch_len: usize,
    smooth_k: usize,
    smooth_d: usize,
) -> (Vec<Option<f64>>, Vec<Option<f64>>) {
    let rsi = calc_rsi(closes, rsi_len);
    calc_stoch_rsi_from_rsi(&rsi, stoch_len, smooth_k, smooth_d)
}

pub fn compute_ema_series(candles: &[Candle], cfg: &EmaConfig) -> Vec<Option<f64>> {
    if candles.is_empty() || cfg.period == 0 {
        return vec![];
    }
    let src: Vec<Option<f64>> = candles
        .iter()
        .map(|c| Some(extract_source(c, cfg.source)))
        .collect();
    calc_ema(&src, cfg.period)
}
