package com.omacharts.android.ui

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.omacharts.android.data.CandleDto
import com.omacharts.android.data.formatAxisTime
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.exp
import kotlin.math.floor
import kotlin.math.ln
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.round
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
        val factor = exp(totalDeltaXPx * 0.0052).coerceIn(0.12, 8.0)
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
        val factor = exp(totalDeltaYPx * 0.0058).coerceIn(0.15, 8.0)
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
    private val useLog: Boolean = logScale && pMin > 0.0 && pMax > pMin
    private val lnPMin: Double = if (useLog) ln(pMin) else 0.0
    private val lnSpan: Double = if (useLog) (ln(pMax) - lnPMin).coerceAtLeast(1e-12) else 1.0
    private val linSpan: Double = (pMax - pMin).coerceAtLeast(1e-12)
    private val invVisCount: Double = 1.0 / visCount.coerceAtLeast(1e-6)
    private val invPlotW: Double = 1.0 / plotW.coerceAtLeast(1f).toDouble()
    private val invPlotH: Double = 1.0 / plotH.coerceAtLeast(1f).toDouble()

    fun idxToX(idx: Double): Float = (((idx - visStart) * invVisCount) * plotW).toFloat()

    fun xToIdx(x: Float): Double = visStart + (x.toDouble() * invPlotW) * visCount

    fun priceToY(price: Double): Float {
        if (useLog) {
            val frac = (ln(price.coerceAtLeast(1e-9)) - lnPMin) / lnSpan
            return ((1.0 - frac) * plotH).toFloat()
        }
        return ((1.0 - (price - pMin) / linSpan) * plotH).toFloat()
    }

    fun yToPrice(y: Float): Double {
        val frac = 1.0 - (y.toDouble() * invPlotH)
        if (useLog) {
            return exp(lnPMin + frac * lnSpan)
        }
        return pMin + frac * linSpan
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

/** TradingView-style nice-number price tick for the right Y-axis and horizontal grid lines. */
data class PriceAxisTick(
    val price: Double,
    val yPx: Float,
    val isMajor: Boolean,
)

/** Clean clock/calendar-aligned tick for the bottom X-axis and vertical grid lines. */
data class TimeAxisTick(
    val epochSec: Long,
    val xPx: Float,
    val label: String,
    val isMajor: Boolean,
)

private val NICE_PRICE_MULTIPLIERS = doubleArrayOf(1.0, 2.0, 2.5, 5.0)
private val NICE_TIME_STEPS_SEC = longArrayOf(
    60L, 300L, 600L, 900L, 1800L,
    3600L, 7200L, 10800L, 14400L, 21600L, 28800L, 43200L,
    86400L, 172800L, 259200L, 432000L, 604800L, 1209600L, 2592000L,
)

private val LOCAL_CALENDAR: ThreadLocal<Calendar> = ThreadLocal.withInitial { Calendar.getInstance() }
private val TICK_HHMM_FMT: ThreadLocal<SimpleDateFormat> = ThreadLocal.withInitial {
    SimpleDateFormat("HH:mm", Locale.getDefault())
}
private val TICK_MMMD_FMT: ThreadLocal<SimpleDateFormat> = ThreadLocal.withInitial {
    SimpleDateFormat("MMM d", Locale.getDefault())
}
private val TICK_MMM_FMT: ThreadLocal<SimpleDateFormat> = ThreadLocal.withInitial {
    SimpleDateFormat("MMM", Locale.getDefault())
}

/**
 * Computes evenly spaced TradingView-style nice-number price ticks (1, 2, 2.5, 5 × 10^n)
 * synchronized with horizontal grid lines, highlighting major round intervals (e.g. 0.05000, 0.05500).
 */
fun computePriceAxisTicks(
    proj: ChartProjection,
    plotHeightDp: Float,
    decimals: Int,
    tickSize: Double = 0.0,
    targetSpacingDp: Float = 44f,
    minSpacingDp: Float = 32f,
): List<PriceAxisTick> {
    if (plotHeightDp <= 24f || proj.plotH <= 1f) return emptyList()
    if (!proj.pMin.isFinite() || !proj.pMax.isFinite() || proj.pMax <= proj.pMin) return emptyList()

    val pxPerDp = proj.plotH / plotHeightDp
    val edgePadPx = 10f * pxPerDp
    val minSpacingPx = minSpacingDp * pxPerDp
    val minDecUnit = 10.0.pow(-decimals.coerceIn(0, 8))
    val minPrecisionStep = max(
        if (tickSize.isFinite() && tickSize > 0.0) tickSize else 0.0,
        minDecUnit,
    )

    val useWideLog = proj.logScale && proj.pMin > 0.0 && (proj.pMax / proj.pMin) >= 1.8
    if (useWideLog) {
        val logMin = log10(proj.pMin)
        val logMax = log10(proj.pMax)
        val decades = (logMax - logMin).coerceAtLeast(1e-6)
        val dpPerDecade = (plotHeightDp / decades).toFloat()
        val mults = when {
            dpPerDecade >= 320f -> doubleArrayOf(1.0, 1.2, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0)
            dpPerDecade >= 180f -> doubleArrayOf(1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0)
            dpPerDecade >= 95f -> doubleArrayOf(1.0, 2.0, 5.0)
            else -> doubleArrayOf(1.0, 3.0)
        }
        val dMin = floor(logMin).toInt()
        val dMax = ceil(logMax).toInt()
        val candidates = mutableListOf<PriceAxisTick>()
        for (d in dMin..dMax) {
            val decade = 10.0.pow(d)
            for (m in mults) {
                val p = m * decade
                if (p < proj.pMin || p > proj.pMax) continue
                val y = proj.priceToY(p)
                if (y in edgePadPx..(proj.plotH - edgePadPx)) {
                    candidates.add(PriceAxisTick(p, y, isMajor = (m == 1.0 || m == 5.0)))
                }
            }
        }
        candidates.sortBy { it.yPx }
        val filtered = mutableListOf<PriceAxisTick>()
        for (t in candidates) {
            val prev = filtered.lastOrNull()
            if (prev == null || abs(t.yPx - prev.yPx) >= minSpacingPx) {
                filtered.add(t)
            } else if (t.isMajor && !prev.isMajor) {
                filtered[filtered.lastIndex] = t
            }
        }
        return filtered
    }

    val span = proj.pMax - proj.pMin
    val desiredCount = (plotHeightDp / targetSpacingDp).coerceIn(3f, 20f).toDouble()
    val rawStep = max(span / desiredCount, minPrecisionStep)
    val baseExp = floor(log10(rawStep)).toInt()

    var bestStep = rawStep
    var bestMult = 1.0
    var bestDiff = Float.POSITIVE_INFINITY
    var fallbackStep = 0.0
    var fallbackMult = 1.0
    var fallbackSpacing = Float.POSITIVE_INFINITY

    for (exp in (baseExp - 1)..(baseExp + 2)) {
        val mag = 10.0.pow(exp)
        for (m in NICE_PRICE_MULTIPLIERS) {
            val step = m * mag
            if (step < minPrecisionStep * (1.0 - 1e-9)) continue
            val decRatio = step / minDecUnit
            if (decRatio < 1e9 && abs(decRatio - round(decRatio)) > 1e-5) continue
            val spacingDp = ((step / span) * plotHeightDp).toFloat()
            if (spacingDp >= minSpacingDp) {
                val diff = abs(spacingDp - targetSpacingDp)
                if (diff < bestDiff) {
                    bestDiff = diff
                    bestStep = step
                    bestMult = m
                }
            } else if (spacingDp > 0f && abs(spacingDp - minSpacingDp) < fallbackSpacing) {
                fallbackSpacing = abs(spacingDp - minSpacingDp)
                fallbackStep = step
                fallbackMult = m
            }
        }
    }

    if (!bestDiff.isFinite() && fallbackStep > 0.0) {
        bestStep = fallbackStep
        bestMult = fallbackMult
    }
    if (!bestStep.isFinite() || bestStep <= 0.0) return emptyList()

    val majorEvery = when (bestMult) {
        1.0 -> 5L
        2.0 -> 5L
        2.5 -> 4L
        5.0 -> 2L
        else -> 5L
    }

    val firstIdx = ceil(proj.pMin / bestStep - 1e-9).toLong()
    val lastIdx = floor(proj.pMax / bestStep + 1e-9).toLong()
    if (lastIdx < firstIdx || (lastIdx - firstIdx) > 80L) return emptyList()

    val out = ArrayList<PriceAxisTick>((lastIdx - firstIdx + 1).toInt())
    for (k in lastIdx downTo firstIdx) {
        val rawPrice = k * bestStep
        val price = if (abs(rawPrice) < bestStep * 1e-9) 0.0 else rawPrice
        val yPx = proj.priceToY(price)
        if (yPx in edgePadPx..(proj.plotH - edgePadPx)) {
            out.add(PriceAxisTick(price = price, yPx = yPx, isMajor = (k % majorEvery == 0L)))
        }
    }
    return out
}

/**
 * Computes clean clock/day-aligned X-axis time ticks synchronized with vertical grid lines,
 * highlighting midnight day-boundary transitions (e.g. "30", "06:00", "12:00", "18:00").
 */
fun computeTimeAxisTicks(
    proj: ChartProjection,
    plotWidthDp: Float,
    targetSpacingDp: Float = 78f,
    minSpacingDp: Float = 62f,
): List<TimeAxisTick> {
    if (plotWidthDp <= 48f || proj.plotW <= 1f || proj.candles.isEmpty()) return emptyList()

    val pxPerDp = proj.plotW / plotWidthDp
    val edgePadPx = 28f * pxPerDp
    val minSpacingPx = minSpacingDp * pxPerDp

    val tStart = proj.xToTime(0f)
    val tEnd = proj.xToTime(proj.plotW)
    val tSpan = (tEnd - tStart).coerceAtLeast(proj.safeStepSec)

    var bestStep = NICE_TIME_STEPS_SEC.last()
    var bestDiff = Float.POSITIVE_INFINITY
    for (step in NICE_TIME_STEPS_SEC) {
        if (step < proj.safeStepSec) continue
        val spacingDp = ((step.toDouble() / tSpan.toDouble()) * plotWidthDp).toFloat()
        if (spacingDp >= minSpacingDp) {
            val diff = abs(spacingDp - targetSpacingDp)
            if (diff < bestDiff) {
                bestDiff = diff
                bestStep = step
            }
        }
    }

    val cal = LOCAL_CALENDAR.get()!!
    val hhmmFmt = TICK_HHMM_FMT.get()!!
    val mmmDFmt = TICK_MMMD_FMT.get()!!
    val mmmFmt = TICK_MMM_FMT.get()!!

    // Align base to local midnight at or before tStart so ticks land cleanly on 00:00, 06:00, 12:00, 18:00
    cal.timeInMillis = tStart * 1000L
    cal.set(Calendar.HOUR_OF_DAY, 0)
    cal.set(Calendar.MINUTE, 0)
    cal.set(Calendar.SECOND, 0)
    cal.set(Calendar.MILLISECOND, 0)
    val localMidnightSec = cal.timeInMillis / 1000L

    val ticks = mutableListOf<TimeAxisTick>()
    var ts = localMidnightSec + ceil(((tStart - localMidnightSec).toDouble() / bestStep.toDouble())).toLong() * bestStep
    var guard = 0
    var lastMonth = -1
    var lastYear = -1

    while (ts <= tEnd && guard < 400) {
        guard++
        val x = proj.timeToX(ts)
        if (x in edgePadPx..(proj.plotW - edgePadPx)) {
            val prev = ticks.lastOrNull()
            if (prev == null || (x - prev.xPx) >= minSpacingPx) {
                cal.timeInMillis = ts * 1000L
                val hour = cal.get(Calendar.HOUR_OF_DAY)
                val minute = cal.get(Calendar.MINUTE)
                val day = cal.get(Calendar.DAY_OF_MONTH)
                val month = cal.get(Calendar.MONTH)
                val year = cal.get(Calendar.YEAR)
                val date = Date(ts * 1000L)

                val isMajor: Boolean
                val label: String
                if (bestStep < 86400L) {
                    val isMidnight = (hour == 0 && minute == 0)
                    isMajor = isMidnight
                    label = when {
                        isMidnight && day == 1 -> mmmFmt.format(date)
                        isMidnight -> day.toString()
                        else -> hhmmFmt.format(date)
                    }
                } else {
                    val monthChanged = (lastMonth != -1 && month != lastMonth) || day == 1
                    val yearChanged = (lastYear != -1 && year != lastYear) || (month == Calendar.JANUARY && day == 1)
                    isMajor = monthChanged || yearChanged
                    label = when {
                        yearChanged -> year.toString()
                        monthChanged -> mmmFmt.format(date)
                        else -> mmmDFmt.format(date)
                    }
                }
                lastMonth = month
                lastYear = year
                ticks.add(TimeAxisTick(epochSec = ts, xPx = x, label = label, isMajor = isMajor))
            }
        }
        ts += bestStep
    }

    // Fallback for charts with wide non-trading gaps where calendar stepping yields < 2 visible ticks
    if (ticks.size < 2) {
        ticks.clear()
        val count = (plotWidthDp / targetSpacingDp).roundToInt().coerceIn(3, 7)
        for (g in 1..count) {
            val x = proj.plotW * (g.toFloat() / (count + 1).toFloat())
            val t = proj.xToTime(x)
            ticks.add(
                TimeAxisTick(
                    epochSec = t,
                    xPx = x,
                    label = formatAxisTime(t, proj.safeStepSec),
                    isMajor = false,
                ),
            )
        }
    }

    return ticks
}
