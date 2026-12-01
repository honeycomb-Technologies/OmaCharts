package com.omacharts.android.data

import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.ln
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.round

private const val MAX_VRVP_BINS = 500
private val NICE_VRVP_MULTS = doubleArrayOf(1.0, 1.2, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0)

private enum class EffectiveVolumeSource {
    GLOBAL,
    NATIVE,
    RANGE_PROXY,
}

data class DynamicVrvpBin(
    val priceLow: Double,
    val priceHigh: Double,
    val upVolume: Double,
    val downVolume: Double,
    val totalVolume: Double,
    val inValueArea: Boolean,
    val isPoc: Boolean,
)

data class DynamicVrvpResult(
    val bins: List<DynamicVrvpBin>,
    val pocPrice: Double,
    val vahPrice: Double,
    val valPrice: Double,
    val maxBinVolume: Double,
    val maxAbsDelta: Double,
    val binStep: Double,
    val usedGlobalVolume: Boolean,
)

/**
 * Stable world-anchored bin step quantized to discrete nice steps (`1, 1.2, 1.5, 2, 2.5, 3, 4, 5, 6, 8 × 10^n`)
 * and snapped to integer multiples of [tickSize] when a valid tick size is available.
 * Matches `omacharts_core::indicators::vrvp::quantize_bin_step` 1:1.
 */
fun quantizeVrvpBinStep(priceSpan: Double, targetRows: Int, tickSize: Double): Double {
    val rows = targetRows.coerceIn(8, MAX_VRVP_BINS).toDouble()
    val raw = priceSpan / rows
    if (!raw.isFinite() || raw <= 0.0) {
        return if (tickSize > 0.0 && tickSize.isFinite()) tickSize else 1e-6
    }

    val baseExp = floor(log10(raw)).toInt()
    var bestStep = raw
    var bestLogErr = Double.POSITIVE_INFINITY
    for (exp in (baseExp - 1)..(baseExp + 1)) {
        val pow10 = 10.0.pow(exp)
        if (!pow10.isFinite() || pow10 <= 0.0) continue
        for (m in NICE_VRVP_MULTS) {
            val cand = m * pow10
            if (!cand.isFinite() || cand <= 0.0) continue
            val err = abs(ln(raw / cand))
            if (err < bestLogErr) {
                bestLogErr = err
                bestStep = cand
            }
        }
    }

    val validTick = tickSize > 0.0 && tickSize.isFinite() && (priceSpan / tickSize) >= 4.0
    if (validTick) {
        val ticks = max(1.0, round(bestStep / tickSize))
        return ticks * tickSize
    }
    return bestStep
}

private data class VrvpGrid(val loIdx: Long, val binsN: Int, val step: Double)

private fun resolveVrvpGrid(
    minPrice: Double,
    maxPrice: Double,
    cfg: VrvpConfigDto,
    tickSize: Double,
): VrvpGrid {
    val span = (maxPrice - minPrice).coerceAtLeast(1e-12)
    var step = if (cfg.rowsLayout == "ticks-per-row") {
        val effTick = if (tickSize > 0.0 && tickSize.isFinite()) {
            tickSize
        } else {
            10.0.pow(floor(log10(span / 100.0)))
        }
        effTick * cfg.ticksPerRow.coerceIn(1, 100_000).toDouble()
    } else {
        quantizeVrvpBinStep(span, cfg.rowCount, tickSize)
    }
    if (!step.isFinite() || step <= 0.0) {
        step = span / 24.0
    }

    var loIdx = floor((minPrice / step) + 1e-9).toLong()
    var hiIdx = ceil((maxPrice / step) - 1e-9).toLong()
    if (hiIdx <= loIdx) hiIdx = loIdx + 1
    var binsN = (hiIdx - loIdx).toInt()
    if (binsN > MAX_VRVP_BINS) {
        val mult = ceil(binsN.toDouble() / MAX_VRVP_BINS.toDouble()).coerceAtLeast(2.0)
        step *= mult
        loIdx = floor((minPrice / step) + 1e-9).toLong()
        hiIdx = ceil((maxPrice / step) - 1e-9).toLong()
        if (hiIdx <= loIdx) hiIdx = loIdx + 1
        binsN = (hiIdx - loIdx).toInt().coerceIn(1, MAX_VRVP_BINS)
    }
    return VrvpGrid(loIdx = loIdx, binsN = binsN, step = step)
}

private fun resolveStableVolumeSource(
    candles: List<CandleDto>,
    requested: String,
): EffectiveVolumeSource {
    if (candles.isEmpty()) return EffectiveVolumeSource.RANGE_PROXY
    var nativePresent = 0
    var globalPresent = 0
    for (c in candles) {
        if (c.volume.isFinite() && c.volume > 0.0) nativePresent++
        val gv = c.globalVolume
        if (gv != null && gv.isFinite() && gv > 0.0) globalPresent++
    }
    val globalConsistent = globalPresent > 0 &&
        (nativePresent == 0 || globalPresent * 10 >= candles.size * 8)

    return when (requested) {
        "native" -> if (nativePresent > 0) EffectiveVolumeSource.NATIVE else EffectiveVolumeSource.RANGE_PROXY
        "global" -> when {
            globalPresent > 0 -> EffectiveVolumeSource.GLOBAL
            nativePresent > 0 -> EffectiveVolumeSource.NATIVE
            else -> EffectiveVolumeSource.RANGE_PROXY
        }
        else -> when {
            globalConsistent -> EffectiveVolumeSource.GLOBAL
            nativePresent > 0 -> EffectiveVolumeSource.NATIVE
            else -> EffectiveVolumeSource.RANGE_PROXY
        }
    }
}

/**
 * TradingView-comparable Visible Range Volume Profile engine matching
 * `omacharts-core/src/indicators/vrvp.rs` 1:1:
 * - World-anchored, tick-quantized price bins (`Number of Rows` or `Ticks Per Row`)
 * - Full-series stable volume source resolution (never flips or mixes scales while panning)
 * - Midpoint POC tie-breaking and TradingView 2-row pair Value Area expansion
 */
fun computeDynamicVrvp(
    candles: List<CandleDto>,
    startIdx: Int,
    endIdx: Int,
    cfg: VrvpConfigDto,
    tickSize: Double = 0.0,
): DynamicVrvpResult? {
    val n = candles.size
    if (n == 0 || !cfg.enabled) return null
    val i0 = startIdx.coerceIn(0, n - 1)
    val i1 = endIdx.coerceIn(i0, n - 1)

    var minP = Double.POSITIVE_INFINITY
    var maxP = Double.NEGATIVE_INFINITY
    for (i in i0..i1) {
        val c = candles[i]
        if (c.low < minP) minP = c.low
        if (c.high > maxP) maxP = c.high
    }
    if (!minP.isFinite() || !maxP.isFinite()) return null
    if (maxP <= minP) {
        val pad = max(max(minP * 0.001, tickSize), 1e-8)
        minP -= pad
        maxP += pad
    }

    val effectiveSource = resolveStableVolumeSource(candles, cfg.volumeSource)
    val grid = resolveVrvpGrid(minP, maxP, cfg, tickSize)
    val binsN = grid.binsN
    val step = grid.step
    val gridMin = grid.loIdx.toDouble() * step

    val upVols = DoubleArray(binsN)
    val dnVols = DoubleArray(binsN)
    var totalVolume = 0.0

    for (i in i0..i1) {
        val c = candles[i]
        val vol: Double
        val buyRatio: Double
        when (effectiveSource) {
            EffectiveVolumeSource.NATIVE -> {
                vol = if (c.volume.isFinite()) max(0.0, c.volume) else 0.0
                buyRatio = if (vol > 0.0 && c.takerBuyVolume.isFinite() && c.takerBuyVolume > 0.0 && c.takerBuyVolume <= vol) {
                    c.takerBuyVolume / vol
                } else if (c.close >= c.open) {
                    1.0
                } else {
                    0.0
                }
            }
            EffectiveVolumeSource.GLOBAL -> {
                val gv = c.globalVolume
                vol = if (gv != null && gv.isFinite() && gv > 0.0) gv else 0.0
                buyRatio = if (c.close >= c.open) 1.0 else 0.0
            }
            EffectiveVolumeSource.RANGE_PROXY -> {
                vol = max(0.0001, (c.high - c.low) / max(c.close, 1e-8)) * 1000.0
                buyRatio = if (c.close >= c.open) 1.0 else 0.0
            }
        }
        if (vol <= 0.0) continue
        totalVolume += vol
        val upV = vol * buyRatio
        val dnV = vol - upV

        val range = c.high - c.low
        if (range <= 1e-12) {
            val b = floor((c.close - gridMin) / step).toInt().coerceIn(0, binsN - 1)
            upVols[b] += upV
            dnVols[b] += dnV
            continue
        }

        val bStart = floor((c.low - gridMin) / step).toInt().coerceIn(0, binsN - 1)
        val bEnd = floor((c.high - gridMin) / step).toInt().coerceIn(0, binsN - 1)
        for (b in bStart..bEnd) {
            val bl = (grid.loIdx + b).toDouble() * step
            val bh = (grid.loIdx + b + 1).toDouble() * step
            val ov = min(c.high, bh) - max(c.low, bl)
            if (ov > 0.0) {
                val w = ov / range
                upVols[b] += upV * w
                dnVols[b] += dnV * w
            }
        }
    }

    if (totalVolume <= 0.0) return null

    val mid = (binsN - 1) * 0.5
    var pocIdx = 0
    var maxBinVol = -1.0
    var maxAbsDelta = 0.0
    val totals = DoubleArray(binsN)
    for (b in 0 until binsN) {
        val t = upVols[b] + dnVols[b]
        totals[b] = t
        maxAbsDelta = max(maxAbsDelta, abs(upVols[b] - dnVols[b]))
        if (t > maxBinVol || (t == maxBinVol && abs(b - mid) < abs(pocIdx - mid))) {
            maxBinVol = t
            pocIdx = b
        }
    }
    if (maxBinVol <= 0.0) return null

    // TradingView 2-row pair Value Area expansion outward from POC
    val targetVa = totalVolume * (cfg.valueAreaPct.coerceIn(10.0, 99.0) / 100.0)
    var loIdx = pocIdx
    var hiIdx = pocIdx
    var acc = totals[pocIdx]
    while (acc < targetVa && (loIdx > 0 || hiIdx + 1 < binsN)) {
        val canUp = hiIdx + 1 < binsN
        val canDn = loIdx > 0
        val upPair = if (canUp) {
            totals[hiIdx + 1] + if (hiIdx + 2 < binsN) totals[hiIdx + 2] else 0.0
        } else {
            -1.0
        }
        val dnPair = if (canDn) {
            totals[loIdx - 1] + if (loIdx >= 2) totals[loIdx - 2] else 0.0
        } else {
            -1.0
        }
        if (upPair >= dnPair && canUp) {
            hiIdx++
            acc += totals[hiIdx]
            if (acc < targetVa && hiIdx + 1 < binsN) {
                hiIdx++
                acc += totals[hiIdx]
            }
        } else if (canDn) {
            loIdx--
            acc += totals[loIdx]
            if (acc < targetVa && loIdx > 0) {
                loIdx--
                acc += totals[loIdx]
            }
        } else {
            break
        }
    }

    val bins = ArrayList<DynamicVrvpBin>(binsN)
    for (b in 0 until binsN) {
        val pl = (grid.loIdx + b).toDouble() * step
        val ph = (grid.loIdx + b + 1).toDouble() * step
        bins.add(
            DynamicVrvpBin(
                priceLow = pl,
                priceHigh = ph,
                upVolume = upVols[b],
                downVolume = dnVols[b],
                totalVolume = totals[b],
                inValueArea = b in loIdx..hiIdx,
                isPoc = b == pocIdx,
            ),
        )
    }

    val pocPrice = (bins[pocIdx].priceLow + bins[pocIdx].priceHigh) * 0.5
    val vahPrice = bins[hiIdx].priceHigh
    val valPrice = bins[loIdx].priceLow

    return DynamicVrvpResult(
        bins = bins,
        pocPrice = pocPrice,
        vahPrice = vahPrice,
        valPrice = valPrice,
        maxBinVolume = max(maxBinVol, 1e-12),
        maxAbsDelta = max(maxAbsDelta, 1e-12),
        binStep = step,
        usedGlobalVolume = effectiveSource == EffectiveVolumeSource.GLOBAL,
    )
}
