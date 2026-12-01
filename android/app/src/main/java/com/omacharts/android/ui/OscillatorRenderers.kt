package com.omacharts.android.ui

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import com.omacharts.android.data.ChartBundleDto
import com.omacharts.android.data.VmcBarDto
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min

/** Symmetric VMC vertical domain matching the dedicated plot canvas (no header collision!). */
const val VMC_Y_MIN = -114.0
const val VMC_Y_MAX = 114.0

// ==================== ALL 8 ZERO-ALLOCATION OSCILLATOR SUB-PANE RENDERERS ====================

fun DrawScope.drawVmcPane(
    cache: ChartDrawCache,
    bundle: ChartBundleDto,
    visStart: Double,
    visCount: Double,
) {
    val bars = bundle.vmc.bars
    val n = bars.size
    if (n == 0) return

    val plotW = size.width
    val plotH = size.height
    val i0 = floor(visStart).toInt().coerceIn(0, n - 1)
    val i1 = ceil(visStart + visCount).toInt().coerceIn(0, n - 1)
    val ySpan = VMC_Y_MAX - VMC_Y_MIN
    val invVis = 1.0 / visCount.coerceAtLeast(1e-6)

    fun idxToX(idx: Double): Float = (((idx - visStart) * invVis) * plotW).toFloat()
    fun vToY(v: Double): Float = ((1.0 - (v.coerceIn(VMC_Y_MIN, VMC_Y_MAX) - VMC_Y_MIN) / ySpan) * plotH).toFloat()
    val yZero = vToY(0.0)

    drawLine(Color(0xFFF8FAFC), Offset(0f, vToY(100.0)), Offset(plotW, vToY(100.0)), strokeWidth = 2.0f)
    drawLine(Color(0x557C6F99), Offset(0f, vToY(60.0)), Offset(plotW, vToY(60.0)), strokeWidth = 1.1f)
    drawLine(Color(0x557C6F99), Offset(0f, vToY(-60.0)), Offset(plotW, vToY(-60.0)), strokeWidth = 1.1f)
    drawLine(Color(0x447C6F99), Offset(0f, vToY(53.0)), Offset(plotW, vToY(53.0)), strokeWidth = 1f, pathEffect = ChartDrawCache.DASH_6_6)
    drawLine(Color(0x447C6F99), Offset(0f, vToY(-53.0)), Offset(plotW, vToY(-53.0)), strokeWidth = 1f, pathEffect = ChartDrawCache.DASH_6_6)
    drawLine(Color(0x559F92B5), Offset(0f, yZero), Offset(plotW, yZero), strokeWidth = 1.1f)

    // Bottom MFI polarity strip
    val pxPerBar = (plotW / visCount).toFloat().coerceAtLeast(1.5f)
    val yStripTop = vToY(-94.0)
    val stripH = max(4f, vToY(-100.0) - yStripTop)
    for (i in i0..i1) {
        val mfi = bars[i].rsiMfi ?: continue
        val x = idxToX(i.toDouble())
        drawRect(
            if (mfi >= 0.0) Color(0xFF22C55E) else Color(0xFFEF4444),
            Offset(x - pxPerBar * 0.5f, yStripTop),
            Size(pxPerBar + 0.5f, stripH),
        )
    }

    // Single-polygon continuous filled wave (1 Path & 1 drawPath instead of N per-bar Paths!)
    fun drawSolidFilledWave(extract: (VmcBarDto) -> Double?, col: Color) {
        val path = cache.primaryPath.apply { rewind() }
        var started = false
        var lastX = 0f
        for (i in i0..i1) {
            val v = extract(bars[i])
            if (v == null) {
                if (started) {
                    path.lineTo(lastX, yZero)
                    path.close()
                    started = false
                }
                continue
            }
            val x = idxToX(i.toDouble())
            val y = vToY(v)
            if (!started) {
                path.moveTo(x, yZero)
                path.lineTo(x, y)
                started = true
            } else {
                path.lineTo(x, y)
            }
            lastX = x
        }
        if (started) {
            path.lineTo(lastX, yZero)
            path.close()
        }
        drawPath(path, col)
    }

    // Dual-sign filled wave (exact zero-crossing interpolation into 2 batched reusable Paths!)
    fun drawDualSignFilledWave(extract: (VmcBarDto) -> Double?, posCol: Color, negCol: Color) {
        val posPath = cache.primaryPath.apply { rewind() }
        val negPath = cache.secondaryPath.apply { rewind() }
        var hasPos = false
        var hasNeg = false
        var prevX = 0f
        var prevV: Double? = null
        for (i in i0..i1) {
            val v = extract(bars[i])
            if (v == null) {
                prevV = null
                continue
            }
            val x = idxToX(i.toDouble())
            val pv = prevV
            if (pv != null) {
                val yPrev = vToY(pv)
                val yCur = vToY(v)
                if ((pv >= 0.0 && v >= 0.0) || (pv <= 0.0 && v <= 0.0)) {
                    val target = if (pv + v >= 0.0) { hasPos = true; posPath } else { hasNeg = true; negPath }
                    target.moveTo(prevX, yZero)
                    target.lineTo(prevX, yPrev)
                    target.lineTo(x, yCur)
                    target.lineTo(x, yZero)
                    target.close()
                } else {
                    // Exact linear crossing at zero so green & red clouds meet cleanly without overlap
                    val frac = (abs(pv) / abs(v - pv)).toFloat().coerceIn(0f, 1f)
                    val xCross = prevX + (x - prevX) * frac
                    val firstTarget = if (pv >= 0.0) { hasPos = true; posPath } else { hasNeg = true; negPath }
                    firstTarget.moveTo(prevX, yZero)
                    firstTarget.lineTo(prevX, yPrev)
                    firstTarget.lineTo(xCross, yZero)
                    firstTarget.close()
                    val secondTarget = if (v >= 0.0) { hasPos = true; posPath } else { hasNeg = true; negPath }
                    secondTarget.moveTo(xCross, yZero)
                    secondTarget.lineTo(x, yCur)
                    secondTarget.lineTo(x, yZero)
                    secondTarget.close()
                }
            }
            prevX = x
            prevV = v
        }
        if (hasPos) drawPath(posPath, posCol)
        if (hasNeg) drawPath(negPath, negCol)
    }

    fun drawLineWave(extract: (VmcBarDto) -> Double?, color: Color, width: Float) {
        val path = cache.primaryPath.apply { rewind() }
        var started = false
        for (i in i0..i1) {
            val v = extract(bars[i]) ?: continue
            val x = idxToX(i.toDouble())
            val y = vToY(v)
            if (!started) { path.moveTo(x, y); started = true } else path.lineTo(x, y)
        }
        if (started) drawPath(path, color, style = Stroke(width = width))
    }

    drawSolidFilledWave({ it.wt1 }, Color(0xD890BFF9))
    drawSolidFilledWave({ it.wt2 }, Color(0xDA212E84))
    drawDualSignFilledWave({ it.rsiMfi }, Color(0x9E3EE145), Color(0x9EFF3D2E))
    drawSolidFilledWave({ it.wtVwap }, Color(0x94F1F5F9))
    drawLineWave({ it.stochK }, Color(0xCC22D3EE), 1.6f)
    drawLineWave({ it.stochD }, Color(0xCCFB7185), 1.5f)
    drawLineWave({ it.rsi }, Color(0xFFD946EF), 2.2f)

    for (div in bundle.vmc.divergences) {
        if (div.endIndex < i0 || div.startIndex > i1) continue
        val col = if (div.kind.contains("bull")) Color(0xFF22C55E) else Color(0xFFEF4444)
        drawLine(
            col,
            Offset(idxToX(div.startIndex.toDouble()), vToY(div.startOsc)),
            Offset(idxToX(div.endIndex.toDouble()), vToY(div.endOsc)),
            strokeWidth = if (div.primary) 2.6f else 1.7f,
        )
    }

    for (sig in bundle.vmc.signals) {
        if (sig.index !in i0..i1) continue
        val x = idxToX(sig.index.toDouble())
        when (sig.kind) {
            "small-bull" -> drawCircle(Color(0xFF22C55E), 4f, Offset(x, vToY(sig.wt2)))
            "small-bear" -> drawCircle(Color(0xFFEF4444), 4f, Offset(x, vToY(sig.wt2)))
            "big-buy" -> drawCircle(Color(0xFF22C55E), 6f, Offset(x, vToY(sig.wt2)))
            "big-sell" -> drawCircle(Color(0xFFEF4444), 6f, Offset(x, vToY(sig.wt2)))
            "div-bear-dot" -> drawCircle(Color(0xFFEF4444), 5.5f, Offset(x, vToY(106.0)))
            "div-bull-dot" -> drawCircle(Color(0xFF22C55E), 5.5f, Offset(x, vToY(-106.0)))
            "gold-buy" -> drawCircle(Color(0xFFFACC15), 7f, Offset(x, vToY(-106.0)))
        }
    }
}

private fun DrawScope.drawOscLine(
    cache: ChartDrawCache,
    series: List<Double?>,
    i0: Int,
    i1: Int,
    visStart: Double,
    visCount: Double,
    vToY: (Double) -> Float,
    color: Color,
    width: Float,
) {
    if (series.isEmpty()) return
    val path = cache.primaryPath.apply { rewind() }
    var started = false
    val plotW = size.width
    val invVis = 1.0 / visCount.coerceAtLeast(1e-6)
    for (i in i0..min(i1, series.lastIndex)) {
        val v = series[i] ?: continue
        val x = (((i - visStart) * invVis) * plotW).toFloat()
        val y = vToY(v)
        if (!started) { path.moveTo(x, y); started = true } else path.lineTo(x, y)
    }
    if (started) drawPath(path, color, style = Stroke(width = width))
}

fun DrawScope.drawRsiPane(cache: ChartDrawCache, bundle: ChartBundleDto, visStart: Double, visCount: Double, palette: OmaPalette) {
    val n = bundle.rsiPane.rsi.size
    if (n == 0) return
    val i0 = floor(visStart).toInt().coerceIn(0, n - 1)
    val i1 = ceil(visStart + visCount).toInt().coerceIn(0, n - 1)
    fun vToY(v: Double): Float = ((1.0 - v.coerceIn(0.0, 100.0) / 100.0) * size.height).toFloat()
    drawRect(palette.accent.copy(alpha = 0.08f), Offset(0f, vToY(70.0)), Size(size.width, vToY(30.0) - vToY(70.0)))
    drawLine(palette.border, Offset(0f, vToY(70.0)), Offset(size.width, vToY(70.0)), 1.2f, pathEffect = ChartDrawCache.DASH_6_6)
    drawLine(palette.border, Offset(0f, vToY(50.0)), Offset(size.width, vToY(50.0)), 1.0f, pathEffect = ChartDrawCache.DASH_6_6)
    drawLine(palette.border, Offset(0f, vToY(30.0)), Offset(size.width, vToY(30.0)), 1.2f, pathEffect = ChartDrawCache.DASH_6_6)
    drawOscLine(cache, bundle.rsiPane.ma, i0, i1, visStart, visCount, ::vToY, Color(0xFFF59E0B), 1.8f)
    drawOscLine(cache, bundle.rsiPane.rsi, i0, i1, visStart, visCount, ::vToY, palette.accent, 2.4f)
}

fun DrawScope.drawStochRsiPane(cache: ChartDrawCache, bundle: ChartBundleDto, visStart: Double, visCount: Double, palette: OmaPalette) {
    val n = bundle.stochRsi.k.size
    if (n == 0) return
    val i0 = floor(visStart).toInt().coerceIn(0, n - 1)
    val i1 = ceil(visStart + visCount).toInt().coerceIn(0, n - 1)
    fun vToY(v: Double): Float = ((1.0 - v.coerceIn(0.0, 100.0) / 100.0) * size.height).toFloat()
    drawLine(palette.border, Offset(0f, vToY(80.0)), Offset(size.width, vToY(80.0)), 1.2f, pathEffect = ChartDrawCache.DASH_6_6)
    drawLine(palette.border, Offset(0f, vToY(20.0)), Offset(size.width, vToY(20.0)), 1.2f, pathEffect = ChartDrawCache.DASH_6_6)
    drawOscLine(cache, bundle.stochRsi.k, i0, i1, visStart, visCount, ::vToY, Color(0xFF22D3EE), 2.1f)
    drawOscLine(cache, bundle.stochRsi.d, i0, i1, visStart, visCount, ::vToY, Color(0xFFFB7185), 1.8f)
}

fun DrawScope.drawMacdPane(cache: ChartDrawCache, bundle: ChartBundleDto, visStart: Double, visCount: Double, palette: OmaPalette) {
    val macd = bundle.macd.macd
    val sig = bundle.macd.signal
    val hist = bundle.macd.hist
    val n = macd.size
    if (n == 0) return
    val i0 = floor(visStart).toInt().coerceIn(0, n - 1)
    val i1 = ceil(visStart + visCount).toInt().coerceIn(0, n - 1)
    var maxAbs = 1e-9
    for (i in i0..i1) {
        macd.getOrNull(i)?.let { maxAbs = max(maxAbs, abs(it)) }
        sig.getOrNull(i)?.let { maxAbs = max(maxAbs, abs(it)) }
        hist.getOrNull(i)?.let { maxAbs = max(maxAbs, abs(it)) }
    }
    maxAbs *= 1.15
    fun vToY(v: Double): Float = ((1.0 - (v + maxAbs) / (2.0 * maxAbs)) * size.height).toFloat()
    val yZero = vToY(0.0)
    drawLine(palette.border, Offset(0f, yZero), Offset(size.width, yZero), 1.2f)
    val barW = ((size.width / visCount).toFloat() * 0.65f).coerceIn(1.5f, 16f)
    val bullCol = palette.up.copy(alpha = 0.68f)
    val bearCol = palette.down.copy(alpha = 0.68f)
    for (i in i0..i1) {
        val h = hist.getOrNull(i) ?: continue
        val x = (((i - visStart) / visCount) * size.width).toFloat()
        val y = vToY(h)
        drawRect(if (h >= 0.0) bullCol else bearCol, Offset(x - barW * 0.5f, min(y, yZero)), Size(barW, max(1.5f, abs(y - yZero))))
    }
    drawOscLine(cache, sig, i0, i1, visStart, visCount, ::vToY, Color(0xFFF59E0B), 1.8f)
    drawOscLine(cache, macd, i0, i1, visStart, visCount, ::vToY, palette.accent, 2.2f)
}

fun DrawScope.drawSqueezePane(bundle: ChartBundleDto, visStart: Double, visCount: Double, palette: OmaPalette) {
    val vals = bundle.squeeze.value
    val sqzOn = bundle.squeeze.sqzOn
    val n = vals.size
    if (n == 0) return
    val i0 = floor(visStart).toInt().coerceIn(0, n - 1)
    val i1 = ceil(visStart + visCount).toInt().coerceIn(0, n - 1)
    var maxAbs = 1e-9
    for (i in i0..i1) vals.getOrNull(i)?.let { maxAbs = max(maxAbs, abs(it)) }
    maxAbs *= 1.18
    fun vToY(v: Double): Float = ((1.0 - (v + maxAbs) / (2.0 * maxAbs)) * size.height).toFloat()
    val yZero = vToY(0.0)
    drawLine(palette.border, Offset(0f, yZero), Offset(size.width, yZero), 1.2f)
    val barW = ((size.width / visCount).toFloat() * 0.68f).coerceIn(1.5f, 16f)
    for (i in i0..i1) {
        val v = vals.getOrNull(i) ?: continue
        val prev = vals.getOrNull(i - 1) ?: 0.0
        val col = when {
            v >= 0.0 && v >= prev -> Color(0xFF22C55E)
            v >= 0.0 -> Color(0xFF15803D)
            v < prev -> Color(0xFFEF4444)
            else -> Color(0xFF991B1B)
        }
        val x = (((i - visStart) / visCount) * size.width).toFloat()
        val y = vToY(v)
        drawRect(col, Offset(x - barW * 0.5f, min(y, yZero)), Size(barW, max(1.5f, abs(y - yZero))))
        val compressed = sqzOn.getOrNull(i) ?: false
        drawCircle(if (compressed) Color(0xFFEF4444) else Color(0xFF22C55E), 3.2f, Offset(x, yZero))
    }
}

fun DrawScope.drawAtrPane(cache: ChartDrawCache, bundle: ChartBundleDto, visStart: Double, visCount: Double) {
    val atr = bundle.atr
    val n = atr.size
    if (n == 0) return
    val i0 = floor(visStart).toInt().coerceIn(0, n - 1)
    val i1 = ceil(visStart + visCount).toInt().coerceIn(0, n - 1)
    var lo = Double.POSITIVE_INFINITY
    var hi = Double.NEGATIVE_INFINITY
    for (i in i0..i1) {
        val v = atr[i] ?: continue
        if (v < lo) lo = v
        if (v > hi) hi = v
    }
    if (!lo.isFinite() || !hi.isFinite() || hi <= lo) return
    val pad = (hi - lo) * 0.12
    val minV = lo - pad
    val maxV = hi + pad
    fun vToY(v: Double): Float = ((1.0 - (v - minV) / (maxV - minV)) * size.height).toFloat()
    drawOscLine(cache, atr, i0, i1, visStart, visCount, ::vToY, Color(0xFFF59E0B), 2.2f)
}

fun DrawScope.drawAdxPane(cache: ChartDrawCache, bundle: ChartBundleDto, visStart: Double, visCount: Double, palette: OmaPalette) {
    val n = bundle.adx.adx.size
    if (n == 0) return
    val i0 = floor(visStart).toInt().coerceIn(0, n - 1)
    val i1 = ceil(visStart + visCount).toInt().coerceIn(0, n - 1)
    fun vToY(v: Double): Float = ((1.0 - v.coerceIn(0.0, 100.0) / 100.0) * size.height).toFloat()
    drawLine(palette.border, Offset(0f, vToY(25.0)), Offset(size.width, vToY(25.0)), 1.2f, pathEffect = ChartDrawCache.DASH_6_6)
    drawOscLine(cache, bundle.adx.diPlus, i0, i1, visStart, visCount, ::vToY, palette.up, 1.8f)
    drawOscLine(cache, bundle.adx.diMinus, i0, i1, visStart, visCount, ::vToY, palette.down, 1.8f)
    drawOscLine(cache, bundle.adx.adx, i0, i1, visStart, visCount, ::vToY, palette.accent, 2.4f)
}

fun DrawScope.drawCvdPane(cache: ChartDrawCache, bundle: ChartBundleDto, visStart: Double, visCount: Double, palette: OmaPalette) {
    val cvd = bundle.cvd.cvd
    val delta = bundle.cvd.barDelta
    val n = cvd.size
    if (n == 0) return
    val i0 = floor(visStart).toInt().coerceIn(0, n - 1)
    val i1 = ceil(visStart + visCount).toInt().coerceIn(0, n - 1)
    var lo = Double.POSITIVE_INFINITY
    var hi = Double.NEGATIVE_INFINITY
    for (i in i0..i1) {
        val v = cvd[i] ?: continue
        if (v < lo) lo = v
        if (v > hi) hi = v
    }
    if (!lo.isFinite() || !hi.isFinite() || hi <= lo) return
    val pad = (hi - lo) * 0.12
    val minV = lo - pad
    val maxV = hi + pad
    fun vToY(v: Double): Float = ((1.0 - (v - minV) / (maxV - minV)) * size.height).toFloat()
    var maxD = 1e-9
    for (i in i0..i1) maxD = max(maxD, abs(delta.getOrElse(i) { 0.0 }))
    val barW = ((size.width / visCount).toFloat() * 0.6f).coerceIn(1.5f, 14f)
    val base = size.height * 0.85f
    val bullCol = palette.up.copy(alpha = 0.45f)
    val bearCol = palette.down.copy(alpha = 0.45f)
    for (i in i0..i1) {
        val d = delta.getOrElse(i) { 0.0 }
        val h = ((abs(d) / maxD) * size.height * 0.25f).toFloat()
        val x = (((i - visStart) / visCount) * size.width).toFloat()
        drawRect(if (d >= 0.0) bullCol else bearCol, Offset(x - barW * 0.5f, if (d >= 0.0) base - h else base), Size(barW, max(1.5f, h)))
    }
    drawOscLine(cache, cvd, i0, i1, visStart, visCount, ::vToY, palette.accent, 2.3f)
}
