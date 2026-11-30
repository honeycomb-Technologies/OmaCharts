use crate::indicators::{EmaConfig, PriceSource};
use crate::types::Candle;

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

pub fn calc_stoch_rsi(
    closes: &[f64],
    rsi_len: usize,
    stoch_len: usize,
    smooth_k: usize,
    smooth_d: usize,
) -> (Vec<Option<f64>>, Vec<Option<f64>>) {
    let rsi = calc_rsi(closes, rsi_len);
    let n = closes.len();
    let mut raw = vec![None; n];
    if stoch_len == 0 {
        return (vec![None; n], vec![None; n]);
    }
    for i in 0..n {
        let Some(cur) = rsi[i] else { continue };
        if i + 1 < stoch_len {
            continue;
        }
        let mut hi = f64::NEG_INFINITY;
        let mut lo = f64::INFINITY;
        let mut ok = true;
        for j in (i + 1 - stoch_len)..=i {
            match rsi[j] {
                Some(v) => {
                    if v > hi { hi = v; }
                    if v < lo { lo = v; }
                }
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if ok {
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
