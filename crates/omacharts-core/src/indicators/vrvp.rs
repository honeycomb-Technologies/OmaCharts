use crate::indicators::{VrvpRowsLayout, VrvpVolumeSource};
use crate::types::Candle;
use serde::{Deserialize, Serialize};

const MAX_VRVP_BINS: usize = 500;
const NICE_VRVP_MULTS: [f64; 10] = [1.0, 1.2, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolumeProfileBin {
    pub price_low: f64,
    pub price_high: f64,
    pub price_mid: f64,
    pub up_volume: f64,
    pub down_volume: f64,
    pub total_volume: f64,
    pub delta: f64,
    pub in_value_area: bool,
    pub is_poc: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EffectiveVolumeSource {
    Global,
    Native,
    RangeProxy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolumeProfileResult {
    pub bins: Vec<VolumeProfileBin>,
    pub poc_index: usize,
    pub poc_price: f64,
    pub vah_price: f64,
    pub val_price: f64,
    pub max_bin_volume: f64,
    pub max_abs_delta: f64,
    pub total_volume: f64,
    pub min_price: f64,
    pub max_price: f64,
    pub bin_step: f64,
    pub effective_source: EffectiveVolumeSource,
    pub bar_count: usize,
}

/// Stable world-anchored bin step quantized to discrete nice steps (`1, 1.2, 1.5, 2, 2.5, 3, 4, 5, 6, 8 × 10^n`)
/// and snapped to integer multiples of `tick_size` when a valid tick size is available.
/// This prevents bin edges from shimmering on small pan/wick shifts while staying within ~±15% of `target_rows`.
pub fn quantize_bin_step(price_span: f64, target_rows: usize, tick_size: f64) -> f64 {
    let rows = target_rows.clamp(8, MAX_VRVP_BINS) as f64;
    let raw = price_span / rows;
    if !raw.is_finite() || raw <= 0.0 {
        return if tick_size > 0.0 && tick_size.is_finite() {
            tick_size
        } else {
            1e-6
        };
    }

    let base_exp = raw.log10().floor() as i32;
    let mut best_step = raw;
    let mut best_log_err = f64::INFINITY;
    for exp in (base_exp - 1)..=(base_exp + 1) {
        let pow10 = 10f64.powi(exp);
        if !pow10.is_finite() || pow10 <= 0.0 {
            continue;
        }
        for &m in &NICE_VRVP_MULTS {
            let cand = m * pow10;
            if !cand.is_finite() || cand <= 0.0 {
                continue;
            }
            let err = (raw / cand).ln().abs();
            if err < best_log_err {
                best_log_err = err;
                best_step = cand;
            }
        }
    }

    let valid_tick = tick_size > 0.0 && tick_size.is_finite() && (price_span / tick_size) >= 4.0;
    if valid_tick {
        let ticks = (best_step / tick_size).round().max(1.0);
        return ticks * tick_size;
    }
    best_step
}

fn resolve_grid(
    min_price: f64,
    max_price: f64,
    rows_layout: VrvpRowsLayout,
    row_count: usize,
    ticks_per_row: usize,
    tick_size: f64,
) -> (i64, usize, f64) {
    let span = (max_price - min_price).max(1e-12);
    let mut step = match rows_layout {
        VrvpRowsLayout::TicksPerRow => {
            let eff_tick = if tick_size > 0.0 && tick_size.is_finite() {
                tick_size
            } else {
                10f64.powf((span / 100.0).log10().floor())
            };
            eff_tick * (ticks_per_row.clamp(1, 100_000) as f64)
        }
        VrvpRowsLayout::NumberOfRows => quantize_bin_step(span, row_count, tick_size),
    };
    if !step.is_finite() || step <= 0.0 {
        step = span / 24.0;
    }

    let mut lo_idx = ((min_price / step) + 1e-9).floor() as i64;
    let mut hi_idx = ((max_price / step) - 1e-9).ceil() as i64;
    if hi_idx <= lo_idx {
        hi_idx = lo_idx + 1;
    }
    let mut bins_n = (hi_idx - lo_idx) as usize;
    if bins_n > MAX_VRVP_BINS {
        let mult = ((bins_n as f64) / (MAX_VRVP_BINS as f64)).ceil().max(2.0);
        step *= mult;
        lo_idx = ((min_price / step) + 1e-9).floor() as i64;
        hi_idx = ((max_price / step) - 1e-9).ceil() as i64;
        if hi_idx <= lo_idx {
            hi_idx = lo_idx + 1;
        }
        bins_n = ((hi_idx - lo_idx) as usize).clamp(1, MAX_VRVP_BINS);
    }

    (lo_idx, bins_n, step)
}

pub fn resolve_stable_volume_source(
    candles: &[Candle],
    requested: VrvpVolumeSource,
) -> EffectiveVolumeSource {
    if candles.is_empty() {
        return EffectiveVolumeSource::RangeProxy;
    }
    let mut native_present = 0usize;
    let mut global_present = 0usize;
    for c in candles {
        if c.volume.is_finite() && c.volume > 0.0 {
            native_present += 1;
        }
        if c.global_volume.is_some_and(|v| v.is_finite() && v > 0.0) {
            global_present += 1;
        }
    }
    // Only auto-select global volume when coverage is consistent across the full series (>=80%),
    // preventing scale cliffs or source flips when panning past partial global-volume history.
    let global_consistent = global_present > 0
        && (native_present == 0 || global_present * 10 >= candles.len() * 8);

    match requested {
        VrvpVolumeSource::Native => {
            if native_present > 0 {
                EffectiveVolumeSource::Native
            } else {
                EffectiveVolumeSource::RangeProxy
            }
        }
        VrvpVolumeSource::Global => {
            if global_present > 0 {
                EffectiveVolumeSource::Global
            } else if native_present > 0 {
                EffectiveVolumeSource::Native
            } else {
                EffectiveVolumeSource::RangeProxy
            }
        }
        VrvpVolumeSource::Auto => {
            if global_consistent {
                EffectiveVolumeSource::Global
            } else if native_present > 0 {
                EffectiveVolumeSource::Native
            } else {
                EffectiveVolumeSource::RangeProxy
            }
        }
    }
}

pub fn compute_volume_profile(
    candles: &[Candle],
    start_index: usize,
    end_index: usize,
    row_count: usize,
    value_area_pct: f64,
    volume_source: VrvpVolumeSource,
    tick_size: f64,
) -> Option<VolumeProfileResult> {
    compute_volume_profile_with_layout(
        candles,
        start_index,
        end_index,
        VrvpRowsLayout::NumberOfRows,
        row_count,
        10,
        value_area_pct,
        volume_source,
        tick_size,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn compute_volume_profile_with_layout(
    candles: &[Candle],
    start_index: usize,
    end_index: usize,
    rows_layout: VrvpRowsLayout,
    row_count: usize,
    ticks_per_row: usize,
    value_area_pct: f64,
    volume_source: VrvpVolumeSource,
    tick_size: f64,
) -> Option<VolumeProfileResult> {
    if candles.is_empty() {
        return None;
    }
    let from = start_index.min(candles.len() - 1);
    let to = end_index.min(candles.len() - 1);
    if to < from {
        return None;
    }

    let mut min_price = f64::INFINITY;
    let mut max_price = f64::NEG_INFINITY;
    for c in &candles[from..=to] {
        if c.low < min_price { min_price = c.low; }
        if c.high > max_price { max_price = c.high; }
    }
    if !min_price.is_finite() || !max_price.is_finite() {
        return None;
    }
    if max_price <= min_price {
        let pad = (min_price * 0.001).max(tick_size).max(1e-8);
        min_price -= pad;
        max_price += pad;
    }

    let effective_source = resolve_stable_volume_source(candles, volume_source);
    let (lo_idx, bins_n, actual_step) = resolve_grid(
        min_price,
        max_price,
        rows_layout,
        row_count,
        ticks_per_row,
        tick_size,
    );
    let grid_min = lo_idx as f64 * actual_step;
    let grid_max = (lo_idx + bins_n as i64) as f64 * actual_step;

    let mut bins: Vec<VolumeProfileBin> = (0..bins_n)
        .map(|i| {
            let lo = (lo_idx + i as i64) as f64 * actual_step;
            let hi = (lo_idx + i as i64 + 1) as f64 * actual_step;
            VolumeProfileBin {
                price_low: lo,
                price_high: hi,
                price_mid: (lo + hi) * 0.5,
                up_volume: 0.0,
                down_volume: 0.0,
                total_volume: 0.0,
                delta: 0.0,
                in_value_area: false,
                is_poc: false,
            }
        })
        .collect();

    let mut total_volume = 0.0;
    for c in &candles[from..=to] {
        let (vol, buy_ratio) = match effective_source {
            EffectiveVolumeSource::Native => {
                let v = if c.volume.is_finite() { c.volume.max(0.0) } else { 0.0 };
                let ratio = if v > 0.0
                    && c.taker_buy_volume.is_finite()
                    && c.taker_buy_volume > 0.0
                    && c.taker_buy_volume <= v
                {
                    c.taker_buy_volume / v
                } else if c.close >= c.open {
                    1.0
                } else {
                    0.0
                };
                (v, ratio)
            }
            EffectiveVolumeSource::Global => {
                // Never mix native volume into a global-volume profile (different exchange scales).
                let v = c
                    .global_volume
                    .filter(|&gv| gv.is_finite() && gv > 0.0)
                    .unwrap_or(0.0);
                (v, if c.close >= c.open { 1.0 } else { 0.0 })
            }
            EffectiveVolumeSource::RangeProxy => {
                let v = ((c.high - c.low) / c.close.max(1e-8)).max(0.0001) * 1000.0;
                (v, if c.close >= c.open { 1.0 } else { 0.0 })
            }
        };
        if vol <= 0.0 {
            continue;
        }
        total_volume += vol;
        let up_v = vol * buy_ratio;
        let down_v = vol - up_v;

        let range = c.high - c.low;
        if range <= 1e-12 {
            let idx = (((c.close - grid_min) / actual_step).floor() as isize)
                .clamp(0, bins_n as isize - 1) as usize;
            bins[idx].up_volume += up_v;
            bins[idx].down_volume += down_v;
            bins[idx].total_volume += vol;
            continue;
        }

        let first = (((c.low - grid_min) / actual_step).floor() as isize)
            .clamp(0, bins_n as isize - 1) as usize;
        let last = (((c.high - grid_min) / actual_step).floor() as isize)
            .clamp(0, bins_n as isize - 1) as usize;
        for b in first..=last {
            let ov_lo = c.low.max(bins[b].price_low);
            let ov_hi = c.high.min(bins[b].price_high);
            let overlap = (ov_hi - ov_lo).max(0.0);
            if overlap <= 0.0 {
                continue;
            }
            let w = overlap / range;
            bins[b].up_volume += up_v * w;
            bins[b].down_volume += down_v * w;
            bins[b].total_volume += vol * w;
        }
    }

    if total_volume <= 0.0 {
        return None;
    }

    let mid = (bins_n as f64 - 1.0) * 0.5;
    let mut poc_index = 0usize;
    let mut max_bin_volume = -1.0f64;
    let mut max_abs_delta = 0.0f64;

    for (i, bin) in bins.iter_mut().enumerate() {
        bin.delta = bin.up_volume - bin.down_volume;
        max_abs_delta = max_abs_delta.max(bin.delta.abs());
        if bin.total_volume > max_bin_volume
            || (bin.total_volume == max_bin_volume
                && (i as f64 - mid).abs() < (poc_index as f64 - mid).abs())
        {
            max_bin_volume = bin.total_volume;
            poc_index = i;
        }
    }

    bins[poc_index].is_poc = true;
    bins[poc_index].in_value_area = true;

    let target_vol = total_volume * (value_area_pct.clamp(10.0, 99.0) / 100.0);
    let mut va_lo = poc_index;
    let mut va_hi = poc_index;
    let mut va_acc = bins[poc_index].total_volume;

    while va_acc < target_vol && (va_lo > 0 || va_hi + 1 < bins_n) {
        let can_up = va_hi + 1 < bins_n;
        let can_dn = va_lo > 0;
        let up_pair = if can_up {
            bins[va_hi + 1].total_volume
                + if va_hi + 2 < bins_n { bins[va_hi + 2].total_volume } else { 0.0 }
        } else {
            -1.0
        };
        let dn_pair = if can_dn {
            bins[va_lo - 1].total_volume
                + if va_lo >= 2 { bins[va_lo - 2].total_volume } else { 0.0 }
        } else {
            -1.0
        };

        if up_pair >= dn_pair && can_up {
            va_hi += 1;
            bins[va_hi].in_value_area = true;
            va_acc += bins[va_hi].total_volume;
            if va_acc < target_vol && va_hi + 1 < bins_n {
                va_hi += 1;
                bins[va_hi].in_value_area = true;
                va_acc += bins[va_hi].total_volume;
            }
        } else if can_dn {
            va_lo -= 1;
            bins[va_lo].in_value_area = true;
            va_acc += bins[va_lo].total_volume;
            if va_acc < target_vol && va_lo > 0 {
                va_lo -= 1;
                bins[va_lo].in_value_area = true;
                va_acc += bins[va_lo].total_volume;
            }
        } else {
            break;
        }
    }

    Some(VolumeProfileResult {
        poc_price: bins[poc_index].price_mid,
        vah_price: bins[va_hi].price_high,
        val_price: bins[va_lo].price_low,
        poc_index,
        max_bin_volume: max_bin_volume.max(1e-12),
        max_abs_delta: max_abs_delta.max(1e-12),
        total_volume,
        min_price: grid_min,
        max_price: grid_max,
        bin_step: actual_step,
        effective_source,
        bar_count: to - from + 1,
        bins,
    })
}
