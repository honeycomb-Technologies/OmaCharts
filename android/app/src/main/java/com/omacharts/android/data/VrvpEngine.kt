package com.omacharts.android.data

import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min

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
    val usedGlobalVolume: Boolean,
)

/**
 * Exact visible-range VRVP engine matching `omacharts-core/src/indicators/vrvp.rs`,
 * executed directly over the currently visible bar window (`startIdx..endIdx`) so
 * panning and pinch-zooming dynamically update the Volume Profile at 60/120fps.
 */
fun computeDynamicVrvp(
    candles: List<CandleDto>,
    startIdx: Int,
    endIdx: Int,
    cfg: VrvpConfigDto,
): DynamicVrvpResult? {
    val n = candles.size
    if (n == 0 || !cfg.enabled) return null
    val i0 = startIdx.coerceIn(0, n - 1)
    val i1 = endIdx.coerceIn(i0, n - 1)
    val rows = cfg.rowCount.coerceIn(12, 400)

    var minP = Double.POSITIVE_INFINITY
    var maxP = Double.NEGATIVE_INFINITY
    var globalCount = 0
    for (i in i0..i1) {
        val c = candles[i]
        if (c.low < minP) minP = c.low
        if (c.high > maxP) maxP = c.high
        if ((c.globalVolume ?: 0.0) > 0.0) globalCount++
    }
    if (!minP.isFinite() || !maxP.isFinite() || maxP <= minP) return null

    val useGlobal = when (cfg.volumeSource) {
        "global" -> true
        "native" -> false
        else -> globalCount > (i1 - i0 + 1) / 3
    }

    val step = (maxP - minP) / rows.toDouble()
    if (step <= 0.0 || !step.isFinite()) return null

    val upVols = DoubleArray(rows)
    val dnVols = DoubleArray(rows)
    var totalVolume = 0.0

    for (i in i0..i1) {
        val c = candles[i]
        val vol = if (useGlobal) (c.globalVolume ?: c.volume) else c.volume
        if (!vol.isFinite() || vol <= 0.0) continue
        totalVolume += vol

        val range = c.high - c.low
        val bull = c.close >= c.open
        if (range <= 1e-12) {
            val b = floor((c.close - minP) / step).toInt().coerceIn(0, rows - 1)
            if (bull) upVols[b] += vol else dnVols[b] += vol
            continue
        }

        val bStart = floor((c.low - minP) / step).toInt().coerceIn(0, rows - 1)
        val bEnd = floor((c.high - minP) / step).toInt().coerceIn(0, rows - 1)
        for (b in bStart..bEnd) {
            val bl = minP + b * step
            val bh = bl + step
            val ov = min(c.high, bh) - max(c.low, bl)
            if (ov > 0.0) {
                val share = vol * (ov / range)
                if (bull) upVols[b] += share else dnVols[b] += share
            }
        }
    }

    if (totalVolume <= 0.0) return null

    var pocIdx = 0
    var maxBinVol = 0.0
    val totals = DoubleArray(rows)
    for (b in 0 until rows) {
        val t = upVols[b] + dnVols[b]
        totals[b] = t
        if (t > maxBinVol) {
            maxBinVol = t
            pocIdx = b
        }
    }
    if (maxBinVol <= 0.0) return null

    // Value Area expansion outward from POC
    val targetVa = totalVolume * (cfg.valueAreaPct.coerceIn(10.0, 99.0) / 100.0)
    var loIdx = pocIdx
    var hiIdx = pocIdx
    var acc = totals[pocIdx]
    while (acc < targetVa && (loIdx > 0 || hiIdx < rows - 1)) {
        val upNext = if (hiIdx + 1 < rows) totals[hiIdx + 1] else -1.0
        val dnNext = if (loIdx > 0) totals[loIdx - 1] else -1.0
        if (upNext >= dnNext && hiIdx + 1 < rows) {
            hiIdx++
            acc += totals[hiIdx]
        } else if (loIdx > 0) {
            loIdx--
            acc += totals[loIdx]
        } else {
            break
        }
    }

    val bins = ArrayList<DynamicVrvpBin>(rows)
    for (b in 0 until rows) {
        val pl = minP + b * step
        val ph = pl + step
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

    val pocPrice = minP + (pocIdx + 0.5) * step
    val vahPrice = minP + (hiIdx + 1) * step
    val valPrice = minP + loIdx * step

    return DynamicVrvpResult(
        bins = bins,
        pocPrice = pocPrice,
        vahPrice = vahPrice,
        valPrice = valPrice,
        maxBinVolume = maxBinVol,
        usedGlobalVolume = useGlobal,
    )
}
