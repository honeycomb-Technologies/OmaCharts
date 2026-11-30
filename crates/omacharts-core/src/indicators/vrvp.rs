use crate::indicators::VrvpVolumeSource;
use crate::types::Candle;
use serde::{Deserialize, Serialize};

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

/// Exact TradingView tick-based row sizing formula:
/// `ticks_per_row = max(1, round(price_span / (target_rows * tick_size)))`.
pub fn quantize_bin_step(price_span: f64, target_rows: usize, tick_size: f64) -> f64 {
    let rows = target_rows.max(8) as f64;
    let raw = price_span / rows;
    if !raw.is_finite() || raw <= 0.0 {
        return tick_size.max(1e-6);
    }
    if tick_size > 0.0 && tick_size.is_finite() {
        let ticks = (raw / tick_size).round().max(1.0);
        return ticks * tick_size;
    }
    let exp = raw.log10().floor();
    let pow10 = 10f64.powf(exp);
    ((raw / pow10) * 2.0).round().max(1.0) / 2.0 * pow10
}

pub fn resolve_stable_volume_source(
    candles: &[Candle],
    requested: VrvpVolumeSource,
) -> EffectiveVolumeSource {
    let mut native_total = 0.0;
    let mut global_total = 0.0;
    for c in candles {
        native_total += c.volume.max(0.0);
        global_total += c.global_volume.unwrap_or(0.0).max(0.0);
    }
    match requested {
        VrvpVolumeSource::Native => {
            if native_total > 0.0 {
                EffectiveVolumeSource::Native
            } else {
                EffectiveVolumeSource::RangeProxy
            }
        }
        VrvpVolumeSource::Global => {
            if global_total > 0.0 {
                EffectiveVolumeSource::Global
            } else if native_total > 0.0 {
                EffectiveVolumeSource::Native
            } else {
                EffectiveVolumeSource::RangeProxy
            }
        }
        VrvpVolumeSource::Auto => {
            if global_total > 0.0 {
                EffectiveVolumeSource::Global
            } else if native_total > 0.0 {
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
    // Exact TradingView `Rows Layout = Number of Rows`: partition visible [min_price..max_price]
    // cleanly into `target_rows` equal bins (e.g. 240 rows on every coin & timeframe without
    // collapsing into fat bars on tight intraday ranges!).
    let target_rows = row_count.clamp(8, 500);
    let grid_min = min_price;
    let grid_max = max_price;
    let bins_n = target_rows;
    let actual_step = (grid_max - grid_min) / bins_n as f64;

    let mut bins: Vec<VolumeProfileBin> = (0..bins_n)
        .map(|i| {
            let lo = grid_min + i as f64 * actual_step;
            let hi = lo + actual_step;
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
                let v = c.volume.max(0.0);
                let ratio = if v > 0.0 && c.taker_buy_volume > 0.0 && c.taker_buy_volume <= v {
                    c.taker_buy_volume / v
                } else if c.close >= c.open {
                    1.0
                } else {
                    0.0
                };
                (v, ratio)
            }
            EffectiveVolumeSource::Global => {
                let v = c.global_volume.unwrap_or(c.volume).max(0.0);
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

        let first = (((c.low - grid_min) / actual_step).floor() as isize).max(0) as usize;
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
