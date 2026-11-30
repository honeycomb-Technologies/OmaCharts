package com.omacharts.android.ui

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.omacharts.android.data.CandleDto
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.exp
import kotlin.math.floor
import kotlin.math.ln
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * TradingView-grade chart viewport supporting:
 * - Zero-drift baseline-anchored two-finger pinch zoom + simultaneous centroid panning
 * - Pure read-only price-bound resolution (zero Compose state mutation during composition)
 * - Container resize / fold-unfold barSpacing preservation anchored to the right edge
 * - Logarithmic & linear Y-axis price scaling + smooth manual Y-axis zoom/pan
 * - Unclamped deep history scroll-back & future right margin
 */
class ChartViewportState {
    var visStart by mutableDoubleStateOf(0.0)
    var visCount by mutableDoubleStateOf(100.0)
    var autoScale by mutableStateOf(true)
    var logScale by mutableStateOf(false)
    var manualPMin by mutableDoubleStateOf(0.0)
    var manualPMax by mutableDoubleStateOf(1.0)

    fun maxBarsFor(candleCount: Int): Double =
        max(120.0, candleCount.toDouble() * 1.15).coerceAtMost(4000.0)

    fun fitToLatest(candleCount: Int, defaultBars: Double = 95.0, rightMarginBars: Double = 10.0) {
        if (candleCount <= 0) return
        visCount = min(max(candleCount.toDouble(), 24.0), defaultBars)
        visStart = max(-6.0, candleCount - visCount + rightMarginBars)
        autoScale = true
    }

    fun clampHorizontal(candleCount: Int) {
        if (candleCount <= 0) return
        val maxBars = maxBarsFor(candleCount)
        visCount = visCount.coerceIn(8.0, maxBars)
        val minStart = -visCount * 0.45
        val maxStart = max(minStart, candleCount - 4.0)
        visStart = visStart.coerceIn(minStart, maxStart)
    }

    /**
     * Preserves visual bar spacing (`px/bar`) anchored to the right edge when the chart container
     * resizes (folding/unfolding Galaxy Z Fold, rotation, or toggling oscillator panes).
     */
    fun onContainerWidthChanged(oldWidthPx: Float, newWidthPx: Float, candleCount: Int) {
        if (oldWidthPx <= 1f || newWidthPx <= 1f || candleCount <= 0) return
        val ratio = (newWidthPx / oldWidthPx).toDouble()
        if (!ratio.isFinite() || abs(ratio - 1.0) < 0.005) return
        val rightEdge = visStart + visCount
        val nextCount = (visCount * ratio).coerceIn(8.0, maxBarsFor(candleCount))
        visCount = nextCount
        visStart = rightEdge - nextCount
        clampHorizontal(candleCount)
    }

    /**
     * Single exact affine baseline-anchored pinch + centroid pan transform.
     * Guarantees the exact bar under [startAnchorFracX] stays glued to [curAnchorFracX]
     * with zero cumulative floating-point drift and zero deadzone stutter.
     */
    fun applyPinchTransform(
        startVisStart: Double,
        startVisCount: Double,
        startAnchorFracX: Double,
        curAnchorFracX: Double,
        scaleX: Double,
        candleCount: Int,
    ) {
        if (candleCount <= 0 || !scaleX.isFinite() || scaleX <= 0.0) return
        val maxBars = maxBarsFor(candleCount)
        val anchorIdx = startVisStart + startAnchorFracX * startVisCount
        val nextCount = (startVisCount / scaleX).coerceIn(8.0, maxBars)
        val rawStart = anchorIdx - curAnchorFracX * nextCount
        val minStart = -nextCount * 0.45
        val maxStart = max(minStart, candleCount - 4.0)
        visCount = nextCount
        visStart = rawStart.coerceIn(minStart, maxStart)
    }

    /** Exact baseline-anchored horizontal pan (1:1 finger tracking with zero cumulative error). */
    fun applyPanFromBaseline(
        startVisStart: Double,
        totalDeltaXPx: Float,
        plotWidthPx: Float,
        candleCount: Int,
    ) {
        if (plotWidthPx <= 1f || candleCount <= 0) return
        val pxPerBar = plotWidthPx.toDouble() / visCount
        val minStart = -visCount * 0.45
        val maxStart = max(minStart, candleCount - 4.0)
        visStart = (startVisStart - totalDeltaXPx.toDouble() / pxPerBar).coerceIn(minStart, maxStart)
    }

    /** Incremental horizontal pan (used by kinetic fling animation). */
    fun panHorizontalPx(deltaPx: Float, plotWidthPx: Float, candleCount: Int) {
        if (plotWidthPx <= 1f || candleCount <= 0) return
        val pxPerBar = plotWidthPx.toDouble() / visCount
        visStart -= deltaPx.toDouble() / pxPerBar
        clampHorizontal(candleCount)
    }

    /** Baseline-anchored Bottom Time X-Axis scale pinned smoothly to the right edge. */
    fun applyXAxisScale(
        startVisStart: Double,
        startVisCount: Double,
        totalDeltaXPx: Float,
        candleCount: Int,
    ) {
        if (candleCount <= 0) return
        val factor = exp((totalDeltaXPx * 0.0052).toDouble()).coerceIn(0.12, 8.0)
        val rightEdge = startVisStart + startVisCount * 0.88
        val nextCount = (startVisCount / factor).coerceIn(8.0, maxBarsFor(candleCount))
        val minStart = -nextCount * 0.45
        val maxStart = max(minStart, candleCount - 4.0)
        visCount = nextCount
        visStart = (rightEdge - nextCount * 0.88).coerceIn(minStart, maxStart)
    }

    /**
     * Pure, read-only price-bound resolution.
     * NEVER mutates Compose state during composition!
     */
    fun resolvePriceBounds(candles: List<CandleDto>): Pair<Double, Double>? {
        val n = candles.size
        if (n == 0) return null
        if (!autoScale && manualPMax > manualPMin && manualPMin.isFinite() && manualPMax.isFinite()) {
            return manualPMin to manualPMax
        }
        val i0 = floor(visStart).toInt().coerceIn(0, n - 1)
        val i1 = ceil(visStart + visCount).toInt().coerceIn(0, n - 1)
        var lo = Double.POSITIVE_INFINITY
        var hi = Double.NEGATIVE_INFINITY
        for (i in i0..i1) {
            val c = candles[i]
            if (c.low < lo) lo = c.low
            if (c.high > hi) hi = c.high
        }
        if (!lo.isFinite() || !hi.isFinite()) return null
        val span = if (hi > lo) hi - lo else max(abs(hi) * 0.01, 1e-6)
        val pad = span * 0.12
        val pMin = if (logScale) max(1e-9, lo - pad) else (lo - pad)
        val pMax = max(pMin + 1e-9, hi + pad)
        return pMin to pMax
    }

    /** Baseline-anchored manual Y-axis zoom & vertical pan (called ONLY from gesture handlers). */
    fun applyManualYTransform(
        startPMin: Double,
        startPMax: Double,
        panDeltaYPx: Float = 0f,
        plotHeightPx: Float = 1f,
        zoomFactor: Double = 1.0,
    ) {
        if (!startPMin.isFinite() || !startPMax.isFinite() || startPMax <= startPMin) return
        val safeH = plotHeightPx.coerceAtLeast(1f).toDouble()
        val zf = zoomFactor.coerceIn(0.15, 8.0)
        if (logScale && startPMin > 0.0 && startPMax > 0.0) {
            val lMin = ln(startPMin)
            val lMax = ln(startPMax)
            val lSpan = lMax - lMin
            val mid = (lMin + lMax) * 0.5 + (panDeltaYPx.toDouble() / safeH) * lSpan
            val half = (lSpan * 0.5 * zf).coerceIn(1e-5, 12.0)
            manualPMin = exp(mid - half).coerceAtLeast(1e-9)
            manualPMax = exp(mid + half)
        } else {
            val span = startPMax - startPMin
            val mid = (startPMin + startPMax) * 0.5 + (panDeltaYPx.toDouble() / safeH) * span
            val half = (span * 0.5 * zf).coerceAtLeast(1e-9)
            manualPMin = mid - half
            manualPMax = mid + half
        }
    }

    /** Baseline-anchored Right Price Y-Axis vertical drag stretch/compress. */
    fun applyYAxisZoomFromBaseline(
        startPMin: Double,
        startPMax: Double,
        totalDeltaYPx: Float,
    ) {
        autoScale = false
        val factor = exp((totalDeltaYPx * 0.0058).toDouble()).coerceIn(0.15, 8.0)
        applyManualYTransform(startPMin, startPMax, panDeltaYPx = 0f, plotHeightPx = 1f, zoomFactor = factor)
    }
}

/** Pure coordinate projector between screen pixels and (bar index / unix time / price). */
data class ChartProjection(
    val plotW: Float,
    val plotH: Float,
    val visStart: Double,
    val visCount: Double,
    val pMin: Double,
    val pMax: Double,
    val logScale: Boolean,
    val candles: List<CandleDto>,
    val stepSec: Long,
) {
    val barCount: Int get() = candles.size
    val safeStepSec: Long get() = stepSec.coerceAtLeast(60L)

    fun idxToX(idx: Double): Float = (((idx - visStart) / visCount) * plotW).toFloat()

    fun xToIdx(x: Float): Double = visStart + (x.toDouble() / plotW.coerceAtLeast(1f).toDouble()) * visCount

    fun priceToY(price: Double): Float {
        if (logScale && pMin > 0.0 && pMax > pMin) {
            val safe = price.coerceAtLeast(1e-9)
            val lMin = ln(pMin)
            val lMax = ln(pMax)
            val frac = (ln(safe) - lMin) / (lMax - lMin)
            return ((1.0 - frac) * plotH).toFloat()
        }
        val span = (pMax - pMin).coerceAtLeast(1e-12)
        return ((1.0 - (price - pMin) / span) * plotH).toFloat()
    }

    fun yToPrice(y: Float): Double {
        val frac = 1.0 - (y.toDouble() / plotH.coerceAtLeast(1f).toDouble())
        if (logScale && pMin > 0.0 && pMax > pMin) {
            val lMin = ln(pMin)
            val lMax = ln(pMax)
            return exp(lMin + frac * (lMax - lMin))
        }
        return pMin + frac * (pMax - pMin)
    }

    /** Maps unix timestamp (including extrapolated future/past timestamps!) to screen X. */
    fun timeToX(ts: Long): Float {
        if (candles.isEmpty()) return 0f
        val firstT = candles.first().time
        val lastT = candles.last().time
        if (ts >= lastT) {
            val extra = (ts - lastT).toDouble() / safeStepSec.toDouble()
            return idxToX((candles.size - 1).toDouble() + extra)
        }
        if (ts <= firstT) {
            val back = (firstT - ts).toDouble() / safeStepSec.toDouble()
            return idxToX(-back)
        }
        // Binary search for exact / interpolated bar index
        var lo = 0
        var hi = candles.lastIndex
        while (lo < hi) {
            val mid = (lo + hi) ushr 1
            if (candles[mid].time < ts) lo = mid + 1 else hi = mid
        }
        if (lo > 0 && candles[lo].time > ts) {
            val t0 = candles[lo - 1].time
            val t1 = candles[lo].time
            val f = if (t1 > t0) (ts - t0).toDouble() / (t1 - t0).toDouble() else 0.0
            return idxToX((lo - 1).toDouble() + f)
        }
        return idxToX(lo.toDouble())
    }

    /** Maps any screen X (including past bar 0 or into future margin) to unix timestamp. */
    fun xToTime(x: Float): Long {
        if (candles.isEmpty()) return System.currentTimeMillis() / 1000L
        val idxF = xToIdx(x)
        val n = candles.size
        if (idxF >= n - 1) {
            val extra = ((idxF - (n - 1)) * safeStepSec).toLong()
            return candles.last().time + extra
        }
        if (idxF <= 0.0) {
            val back = ((-idxF) * safeStepSec).toLong()
            return candles.first().time - back
        }
        val idx = idxF.roundToInt().coerceIn(0, n - 1)
        return candles[idx].time
    }
}
