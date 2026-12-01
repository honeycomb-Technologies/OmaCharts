use crate::indicators::math::{calc_ema, calc_rma, calc_rsi, calc_sma, calc_stoch_rsi, extract_source};
use crate::indicators::{
    AdxConfig, AtrConfig, BollingerConfig, IchimokuConfig, KeltnerConfig, MacdConfig, PsarConfig,
    RsiPaneConfig, SmaConfig, SqueezeConfig, StochRsiPaneConfig, SupertrendConfig, VwapConfig,
};
use crate::types::Candle;
use std::collections::VecDeque;

// ==================== SHARED TRUE RANGE / ATR / STDEV ====================

pub fn calc_true_range(candles: &[Candle]) -> Vec<Option<f64>> {
    let n = candles.len();
    let mut out = vec![None; n];
    for i in 0..n {
        let c = &candles[i];
        let tr = if i == 0 {
            (c.high - c.low).max(0.0)
        } else {
            let pc = candles[i - 1].close;
            (c.high - c.low)
                .max((c.high - pc).abs())
                .max((c.low - pc).abs())
        };
        out[i] = Some(tr);
    }
    out
}

pub fn calc_atr(candles: &[Candle], period: usize) -> Vec<Option<f64>> {
    let tr = calc_true_range(candles);
    calc_rma(&tr, period)
}

/// Population standard deviation matching TradingView's `ta.stdev(src, len)`.
pub fn calc_stdev(values: &[Option<f64>], period: usize) -> Vec<Option<f64>> {
    let n = values.len();
    let mut out = vec![None; n];
    if period == 0 || n < period {
        return out;
    }
    for i in (period - 1)..n {
        let mut sum = 0.0;
        let mut valid = true;
        for v in &values[(i + 1 - period)..=i] {
            if let Some(x) = v.filter(|x| x.is_finite()) {
                sum += x;
            } else {
                valid = false;
                break;
            }
        }
        if !valid {
            continue;
        }
        let mean = sum / period as f64;
        let mut var = 0.0;
        for v in &values[(i + 1 - period)..=i] {
            let d = v.unwrap() - mean;
            var += d * d;
        }
        out[i] = Some((var / period as f64).sqrt());
    }
    out
}

fn rolling_highest(values: &[f64], period: usize) -> Vec<Option<f64>> {
    let n = values.len();
    let mut out = vec![None; n];
    if period == 0 || n < period {
        return out;
    }
    let mut dq: VecDeque<(usize, f64)> = VecDeque::with_capacity(period);
    for (i, &v) in values.iter().enumerate() {
        let win_start = i.saturating_add(1).saturating_sub(period);
        while let Some(&(idx, _)) = dq.front() {
            if idx < win_start {
                dq.pop_front();
            } else {
                break;
            }
        }
        while let Some(&(_, back)) = dq.back() {
            if back <= v {
                dq.pop_back();
            } else {
                break;
            }
        }
        dq.push_back((i, v));
        if i + 1 >= period {
            out[i] = dq.front().map(|&(_, hi)| hi);
        }
    }
    out
}

fn rolling_lowest(values: &[f64], period: usize) -> Vec<Option<f64>> {
    let n = values.len();
    let mut out = vec![None; n];
    if period == 0 || n < period {
        return out;
    }
    let mut dq: VecDeque<(usize, f64)> = VecDeque::with_capacity(period);
    for (i, &v) in values.iter().enumerate() {
        let win_start = i.saturating_add(1).saturating_sub(period);
        while let Some(&(idx, _)) = dq.front() {
            if idx < win_start {
                dq.pop_front();
            } else {
                break;
            }
        }
        while let Some(&(_, back)) = dq.back() {
            if back >= v {
                dq.pop_back();
            } else {
                break;
            }
        }
        dq.push_back((i, v));
        if i + 1 >= period {
            out[i] = dq.front().map(|&(_, lo)| lo);
        }
    }
    out
}

// ==================== MAIN-PANE OVERLAYS ====================

pub fn compute_sma_series(candles: &[Candle], cfg: &SmaConfig) -> Vec<Option<f64>> {
    if candles.is_empty() || cfg.period == 0 {
        return Vec::new();
    }
    let src: Vec<Option<f64>> = candles
        .iter()
        .map(|c| Some(extract_source(c, cfg.source)))
        .collect();
    calc_sma(&src, cfg.period)
}

#[derive(Debug, Clone, Default)]
pub struct BollingerResult {
    pub basis: Vec<Option<f64>>,
    pub upper: Vec<Option<f64>>,
    pub lower: Vec<Option<f64>>,
}

pub fn compute_bollinger(candles: &[Candle], cfg: &BollingerConfig) -> BollingerResult {
    let n = candles.len();
    if n == 0 || cfg.period == 0 {
        return BollingerResult::default();
    }
    let src: Vec<Option<f64>> = candles.iter().map(|c| Some(c.close)).collect();
    let basis = calc_sma(&src, cfg.period);
    let sd = calc_stdev(&src, cfg.period);
    let mut upper = vec![None; n];
    let mut lower = vec![None; n];
    for i in 0..n {
        if let (Some(m), Some(s)) = (basis[i], sd[i]) {
            upper[i] = Some(m + cfg.mult * s);
            lower[i] = Some(m - cfg.mult * s);
        }
    }
    BollingerResult {
        basis,
        upper,
        lower,
    }
}

#[derive(Debug, Clone, Default)]
pub struct VwapResult {
    pub vwap: Vec<Option<f64>>,
    pub upper_1: Vec<Option<f64>>,
    pub lower_1: Vec<Option<f64>>,
    pub upper_2: Vec<Option<f64>>,
    pub lower_2: Vec<Option<f64>>,
}

/// Institutional UTC daily session VWAP with ±1σ and ±2σ volume-weighted standard deviation bands.
pub fn compute_vwap(candles: &[Candle], _cfg: &VwapConfig) -> VwapResult {
    let n = candles.len();
    if n == 0 {
        return VwapResult::default();
    }
    let mut vwap = vec![None; n];
    let mut upper_1 = vec![None; n];
    let mut lower_1 = vec![None; n];
    let mut upper_2 = vec![None; n];
    let mut lower_2 = vec![None; n];

    let mut cur_day: i64 = i64::MIN;
    let mut cum_pv = 0.0;
    let mut cum_p2v = 0.0;
    let mut cum_v = 0.0;

    for (i, c) in candles.iter().enumerate() {
        let day = c.time.div_euclid(86_400);
        if day != cur_day {
            cur_day = day;
            cum_pv = 0.0;
            cum_p2v = 0.0;
            cum_v = 0.0;
        }
        let tp = (c.high + c.low + c.close) / 3.0;
        let vol = c.global_volume.unwrap_or(c.volume).max(0.0);
        let w = if vol > 0.0 { vol } else { 1.0 };
        cum_pv += tp * w;
        cum_p2v += tp * tp * w;
        cum_v += w;
        if cum_v > 0.0 {
            let v = cum_pv / cum_v;
            let var = (cum_p2v / cum_v - v * v).max(0.0);
            let sd = var.sqrt();
            vwap[i] = Some(v);
            upper_1[i] = Some(v + sd);
            lower_1[i] = Some(v - sd);
            upper_2[i] = Some(v + 2.0 * sd);
            lower_2[i] = Some(v - 2.0 * sd);
        }
    }

    VwapResult {
        vwap,
        upper_1,
        lower_1,
        upper_2,
        lower_2,
    }
}

#[derive(Debug, Clone, Default)]
pub struct SupertrendResult {
    pub line: Vec<Option<f64>>,
    pub bullish: Vec<bool>,
    /// `Some(true)` on bullish flip, `Some(false)` on bearish flip
    pub flip: Vec<Option<bool>>,
}

/// Exact TradingView `ta.supertrend(factor, atr_period)`.
pub fn compute_supertrend(candles: &[Candle], cfg: &SupertrendConfig) -> SupertrendResult {
    let n = candles.len();
    if n == 0 || cfg.atr_period == 0 {
        return SupertrendResult::default();
    }
    let atr = calc_atr(candles, cfg.atr_period);
    let mut final_upper = vec![0.0_f64; n];
    let mut final_lower = vec![0.0_f64; n];
    let mut line = vec![None; n];
    let mut bullish = vec![true; n];
    let mut flip = vec![None; n];

    let mut started = false;
    for i in 0..n {
        let Some(a) = atr[i] else {
            continue;
        };
        let hl2 = (candles[i].high + candles[i].low) * 0.5;
        let basic_upper = hl2 + cfg.factor * a;
        let basic_lower = hl2 - cfg.factor * a;

        if !started {
            final_upper[i] = basic_upper;
            final_lower[i] = basic_lower;
            bullish[i] = candles[i].close >= hl2;
            line[i] = Some(if bullish[i] { final_lower[i] } else { final_upper[i] });
            started = true;
            continue;
        }

        let prev_close = candles[i - 1].close;
        final_upper[i] = if basic_upper < final_upper[i - 1] || prev_close > final_upper[i - 1] {
            basic_upper
        } else {
            final_upper[i - 1]
        };
        final_lower[i] = if basic_lower > final_lower[i - 1] || prev_close < final_lower[i - 1] {
            basic_lower
        } else {
            final_lower[i - 1]
        };

        let prev_bull = bullish[i - 1];
        let cur_bull = if prev_bull {
            candles[i].close >= final_lower[i]
        } else {
            candles[i].close > final_upper[i]
        };
        bullish[i] = cur_bull;
        line[i] = Some(if cur_bull {
            final_lower[i]
        } else {
            final_upper[i]
        });
        if cur_bull != prev_bull {
            flip[i] = Some(cur_bull);
        }
    }

    SupertrendResult {
        line,
        bullish,
        flip,
    }
}

#[derive(Debug, Clone, Default)]
pub struct IchimokuResult {
    pub tenkan: Vec<Option<f64>>,
    pub kijun: Vec<Option<f64>>,
    /// Projected forward by `displacement` bars (length = `n + displacement`)
    pub span_a: Vec<Option<f64>>,
    /// Projected forward by `displacement` bars (length = `n + displacement`)
    pub span_b: Vec<Option<f64>>,
    /// Lagged backward by `displacement` bars (index `i` holds close of `i + displacement`)
    pub chikou: Vec<Option<f64>>,
    pub displacement: usize,
}

pub fn compute_ichimoku(candles: &[Candle], cfg: &IchimokuConfig) -> IchimokuResult {
    let n = candles.len();
    let disp = cfg.displacement.max(1);
    if n == 0 {
        return IchimokuResult::default();
    }
    let highs: Vec<f64> = candles.iter().map(|c| c.high).collect();
    let lows: Vec<f64> = candles.iter().map(|c| c.low).collect();

    let donchian = |len: usize| -> Vec<Option<f64>> {
        let hi = rolling_highest(&highs, len);
        let lo = rolling_lowest(&lows, len);
        (0..n)
            .map(|i| match (hi[i], lo[i]) {
                (Some(h), Some(l)) => Some((h + l) * 0.5),
                _ => None,
            })
            .collect()
    };

    let tenkan = donchian(cfg.conversion_len.max(1));
    let kijun = donchian(cfg.base_len.max(1));
    let raw_span_b = donchian(cfg.span_b_len.max(1));

    let mut span_a = vec![None; n + disp];
    let mut span_b = vec![None; n + disp];
    let mut chikou = vec![None; n];

    for i in 0..n {
        if let (Some(t), Some(k)) = (tenkan[i], kijun[i]) {
            span_a[i + disp] = Some((t + k) * 0.5);
        }
        if let Some(sb) = raw_span_b[i] {
            span_b[i + disp] = Some(sb);
        }
        if i + disp < n {
            chikou[i] = Some(candles[i + disp].close);
        }
    }

    IchimokuResult {
        tenkan,
        kijun,
        span_a,
        span_b,
        chikou,
        displacement: disp,
    }
}

/// Exact Wilder Parabolic SAR (`ta.sar(start, inc, max)`). Returns `(price, is_uptrend)`.
pub fn compute_psar(candles: &[Candle], cfg: &PsarConfig) -> Vec<Option<(f64, bool)>> {
    let n = candles.len();
    let mut out = vec![None; n];
    if n < 2 {
        return out;
    }

    let start = cfg.start.clamp(0.001, 0.2);
    let inc = cfg.increment.clamp(0.001, 0.2);
    let max_af = cfg.maximum.clamp(start, 1.0);

    let mut uptrend = candles[1].close >= candles[0].close;
    let mut sar = if uptrend { candles[0].low } else { candles[0].high };
    let mut ep = if uptrend { candles[1].high } else { candles[1].low };
    let mut af = start;

    out[0] = Some((sar, uptrend));
    for i in 1..n {
        let mut next_sar = sar + af * (ep - sar);
        if uptrend {
            let prev_lo = candles[i - 1].low;
            let prev2_lo = if i >= 2 { candles[i - 2].low } else { prev_lo };
            next_sar = next_sar.min(prev_lo).min(prev2_lo);
            if candles[i].low < next_sar {
                uptrend = false;
                next_sar = ep;
                ep = candles[i].low;
                af = start;
            } else if candles[i].high > ep {
                ep = candles[i].high;
                af = (af + inc).min(max_af);
            }
        } else {
            let prev_hi = candles[i - 1].high;
            let prev2_hi = if i >= 2 { candles[i - 2].high } else { prev_hi };
            next_sar = next_sar.max(prev_hi).max(prev2_hi);
            if candles[i].high > next_sar {
                uptrend = true;
                next_sar = ep;
                ep = candles[i].high;
                af = start;
            } else if candles[i].low < ep {
                ep = candles[i].low;
                af = (af + inc).min(max_af);
            }
        }
        sar = next_sar;
        out[i] = Some((sar, uptrend));
    }
    out
}

#[derive(Debug, Clone, Default)]
pub struct KeltnerResult {
    pub basis: Vec<Option<f64>>,
    pub upper: Vec<Option<f64>>,
    pub lower: Vec<Option<f64>>,
}

pub fn compute_keltner(candles: &[Candle], cfg: &KeltnerConfig) -> KeltnerResult {
    let n = candles.len();
    if n == 0 || cfg.ema_period == 0 || cfg.atr_period == 0 {
        return KeltnerResult::default();
    }
    let closes: Vec<Option<f64>> = candles.iter().map(|c| Some(c.close)).collect();
    let basis = calc_ema(&closes, cfg.ema_period);
    let atr = calc_atr(candles, cfg.atr_period);
    let mut upper = vec![None; n];
    let mut lower = vec![None; n];
    for i in 0..n {
        if let (Some(b), Some(a)) = (basis[i], atr[i]) {
            upper[i] = Some(b + cfg.mult * a);
            lower[i] = Some(b - cfg.mult * a);
        }
    }
    KeltnerResult {
        basis,
        upper,
        lower,
    }
}

// ==================== OSCILLATOR SUB-PANES ====================

#[derive(Debug, Clone, Default)]
pub struct RsiPaneResult {
    pub rsi: Vec<Option<f64>>,
    pub ma: Vec<Option<f64>>,
}

pub fn compute_rsi_pane(candles: &[Candle], cfg: &RsiPaneConfig) -> RsiPaneResult {
    if candles.is_empty() {
        return RsiPaneResult::default();
    }
    let closes: Vec<f64> = candles.iter().map(|c| c.close).collect();
    let rsi = calc_rsi(&closes, cfg.period.max(2));
    let ma = calc_sma(&rsi, cfg.ma_period.max(1));
    RsiPaneResult { rsi, ma }
}

#[derive(Debug, Clone, Default)]
pub struct MacdResult {
    pub macd: Vec<Option<f64>>,
    pub signal: Vec<Option<f64>>,
    pub hist: Vec<Option<f64>>,
}

pub fn compute_macd(candles: &[Candle], cfg: &MacdConfig) -> MacdResult {
    let n = candles.len();
    if n == 0 {
        return MacdResult::default();
    }
    let closes: Vec<Option<f64>> = candles.iter().map(|c| Some(c.close)).collect();
    let fast = calc_ema(&closes, cfg.fast_len.max(1));
    let slow = calc_ema(&closes, cfg.slow_len.max(2));
    let mut macd = vec![None; n];
    for i in 0..n {
        if let (Some(f), Some(s)) = (fast[i], slow[i]) {
            macd[i] = Some(f - s);
        }
    }
    let signal = calc_ema(&macd, cfg.signal_len.max(1));
    let mut hist = vec![None; n];
    for i in 0..n {
        if let (Some(m), Some(sg)) = (macd[i], signal[i]) {
            hist[i] = Some(m - sg);
        }
    }
    MacdResult { macd, signal, hist }
}

#[derive(Debug, Clone, Default)]
pub struct StochRsiResult {
    pub k: Vec<Option<f64>>,
    pub d: Vec<Option<f64>>,
}

pub fn compute_stoch_rsi_pane(candles: &[Candle], cfg: &StochRsiPaneConfig) -> StochRsiResult {
    if candles.is_empty() {
        return StochRsiResult::default();
    }
    let closes: Vec<f64> = candles.iter().map(|c| c.close).collect();
    let (k, d) = calc_stoch_rsi(
        &closes,
        cfg.rsi_len.max(2),
        cfg.stoch_len.max(2),
        cfg.smooth_k.max(1),
        cfg.smooth_d.max(1),
    );
    StochRsiResult { k, d }
}

#[derive(Debug, Clone, Default)]
pub struct SqueezeResult {
    pub val: Vec<Option<f64>>,
    /// `true` when Bollinger Bands sit strictly inside Keltner Channels (compression / squeeze ON)
    pub sqz_on: Vec<bool>,
}

/// Exact TradingView LazyBear Squeeze Momentum Indicator (`SQZMOM_LB`).
pub fn compute_squeeze(candles: &[Candle], cfg: &SqueezeConfig) -> SqueezeResult {
    let n = candles.len();
    let len = cfg.bb_len.max(2);
    let kc_len = cfg.kc_len.max(2);
    if n < len.max(kc_len) {
        return SqueezeResult::default();
    }

    let closes: Vec<Option<f64>> = candles.iter().map(|c| Some(c.close)).collect();
    let highs: Vec<f64> = candles.iter().map(|c| c.high).collect();
    let lows: Vec<f64> = candles.iter().map(|c| c.low).collect();

    let basis = calc_sma(&closes, len);
    let dev = calc_stdev(&closes, len);
    let ma = calc_sma(&closes, kc_len);
    let tr = calc_true_range(candles);
    let range_ma = calc_sma(&tr, kc_len);

    let hi_kc = rolling_highest(&highs, kc_len);
    let lo_kc = rolling_lowest(&lows, kc_len);

    let mut sqz_on = vec![false; n];
    let mut delta = vec![None; n];
    for i in 0..n {
        if let (Some(b), Some(sd), Some(m), Some(rm)) = (basis[i], dev[i], ma[i], range_ma[i]) {
            let upper_bb = b + cfg.bb_mult * sd;
            let lower_bb = b - cfg.bb_mult * sd;
            let upper_kc = m + cfg.kc_mult * rm;
            let lower_kc = m - cfg.kc_mult * rm;
            sqz_on[i] = lower_bb > lower_kc && upper_bb < upper_kc;
        }
        if let (Some(hh), Some(ll), Some(m)) = (hi_kc[i], lo_kc[i], ma[i]) {
            let mid = ((hh + ll) * 0.5 + m) * 0.5;
            delta[i] = Some(candles[i].close - mid);
        }
    }

    // Linear regression value at the current bar (`ta.linreg(delta, kc_len, 0)`)
    let mut val = vec![None; n];
    let kf = kc_len as f64;
    let sum_x = (0..kc_len).map(|k| k as f64).sum::<f64>();
    let sum_x2 = (0..kc_len).map(|k| (k * k) as f64).sum::<f64>();
    let denom = kf * sum_x2 - sum_x * sum_x;

    if denom.abs() > 1e-12 {
        for i in (kc_len - 1)..n {
            let mut sum_y = 0.0;
            let mut sum_xy = 0.0;
            let mut ok = true;
            for k in 0..kc_len {
                match delta[i + 1 - kc_len + k] {
                    Some(y) if y.is_finite() => {
                        sum_y += y;
                        sum_xy += (k as f64) * y;
                    }
                    _ => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok {
                let slope = (kf * sum_xy - sum_x * sum_y) / denom;
                let intercept = (sum_y - slope * sum_x) / kf;
                val[i] = Some(intercept + slope * (kc_len - 1) as f64);
            }
        }
    }

    SqueezeResult { val, sqz_on }
}

pub fn compute_atr_pane(candles: &[Candle], cfg: &AtrConfig) -> Vec<Option<f64>> {
    calc_atr(candles, cfg.period.max(2))
}

#[derive(Debug, Clone, Default)]
pub struct AdxResult {
    pub adx: Vec<Option<f64>>,
    pub di_plus: Vec<Option<f64>>,
    pub di_minus: Vec<Option<f64>>,
}

/// Exact Wilder ADX / DMI (`ta.dmi(di_len, adx_len)`).
pub fn compute_adx(candles: &[Candle], cfg: &AdxConfig) -> AdxResult {
    let n = candles.len();
    let len = cfg.period.max(2);
    if n < 2 {
        return AdxResult::default();
    }
    let tr = calc_true_range(candles);
    let mut dm_plus = vec![None; n];
    let mut dm_minus = vec![None; n];
    dm_plus[0] = Some(0.0);
    dm_minus[0] = Some(0.0);
    for i in 1..n {
        let up = candles[i].high - candles[i - 1].high;
        let dn = candles[i - 1].low - candles[i].low;
        dm_plus[i] = Some(if up > dn && up > 0.0 { up } else { 0.0 });
        dm_minus[i] = Some(if dn > up && dn > 0.0 { dn } else { 0.0 });
    }
    let s_tr = calc_rma(&tr, len);
    let s_plus = calc_rma(&dm_plus, len);
    let s_minus = calc_rma(&dm_minus, len);

    let mut di_plus = vec![None; n];
    let mut di_minus = vec![None; n];
    let mut dx = vec![None; n];
    for i in 0..n {
        if let (Some(t), Some(p), Some(m)) = (s_tr[i], s_plus[i], s_minus[i]) {
            let dp = if t > 1e-12 { 100.0 * p / t } else { 0.0 };
            let dm = if t > 1e-12 { 100.0 * m / t } else { 0.0 };
            di_plus[i] = Some(dp);
            di_minus[i] = Some(dm);
            let sum = dp + dm;
            dx[i] = Some(if sum > 1e-12 {
                100.0 * (dp - dm).abs() / sum
            } else {
                0.0
            });
        }
    }
    let adx = calc_rma(&dx, cfg.smoothing.max(2));
    AdxResult {
        adx,
        di_plus,
        di_minus,
    }
}

#[derive(Debug, Clone, Default)]
pub struct CvdResult {
    pub cvd: Vec<Option<f64>>,
    pub bar_delta: Vec<f64>,
}

/// Cumulative Volume Delta (uses native taker buy/sell volume when available, else intrabar
/// candle pressure split on global volume so Strike & Yahoo assets get smooth CVD).
pub fn compute_cvd(candles: &[Candle]) -> CvdResult {
    let n = candles.len();
    if n == 0 {
        return CvdResult::default();
    }
    let mut cvd = vec![None; n];
    let mut bar_delta = vec![0.0; n];
    let mut acc = 0.0;
    for (i, c) in candles.iter().enumerate() {
        let vol = c.global_volume.unwrap_or(c.volume).max(0.0);
        let d = if c.volume > 0.0 && c.taker_buy_volume > 0.0 && c.taker_buy_volume <= c.volume {
            let buy_frac = (c.taker_buy_volume / c.volume).clamp(0.0, 1.0);
            vol * (2.0 * buy_frac - 1.0)
        } else {
            let range = (c.high - c.low).max(1e-12);
            let frac = ((c.close - c.low) / range).clamp(0.0, 1.0);
            vol * (2.0 * frac - 1.0)
        };
        bar_delta[i] = d;
        acc += d;
        cvd[i] = Some(acc);
    }
    CvdResult { cvd, bar_delta }
}
