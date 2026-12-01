package com.omacharts.android.ui

import android.graphics.Paint
import android.graphics.Typeface
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.CandleDto
import com.omacharts.android.data.CandleStyleMode
import com.omacharts.android.data.ChartBundleDto
import com.omacharts.android.data.ChartPt
import com.omacharts.android.data.DrawingDto
import com.omacharts.android.data.DynamicVrvpResult
import com.omacharts.android.data.HandleKind
import com.omacharts.android.data.MobileDrawingTool
import com.omacharts.android.data.VmcBarDto
import com.omacharts.android.data.clipRayToViewport
import com.omacharts.android.data.extractDrawingHandles
import com.omacharts.android.data.formatPrice
import com.omacharts.android.data.formatSignedPct
import com.omacharts.android.data.parseHexColor
import com.omacharts.android.data.readPt
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min

data class DrawingDraftPreview(
    val tool: MobileDrawingTool,
    val p1: ChartPt,
    val p2: ChartPt,
    val p3: ChartPt? = null,
    val brushPoints: List<ChartPt> = emptyList(),
)

private fun linePathEffect(style: String): PathEffect? = when (style) {
    "dashed" -> PathEffect.dashPathEffect(floatArrayOf(14f, 9f), 0f)
    "dotted" -> PathEffect.dashPathEffect(floatArrayOf(4f, 6f), 0f)
    else -> null
}

private fun DrawScope.drawCanvasLabel(
    text: String,
    x: Float,
    y: Float,
    textColor: Color,
    bgColor: Color? = null,
    textSizePx: Float = 11.5.sp.toPx(),
) {
    val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = textColor.toArgb()
        textSize = textSizePx
        typeface = Typeface.MONOSPACE
    }
    val w = paint.measureText(text)
    val fm = paint.fontMetrics
    val h = fm.descent - fm.ascent
    if (bgColor != null) {
        val padH = textSizePx * 0.28f
        val padV = textSizePx * 0.18f
        drawRect(
            color = bgColor,
            topLeft = Offset(x - padH, y - h + fm.descent - padV),
            size = Size(w + padH * 2f, h + padV * 2f),
        )
    }
    drawContext.canvas.nativeCanvas.drawText(text, x, y, paint)
}

/**
 * Full TradingView-grade main chart renderer:
 * Grid, Volume Bars, Dynamic Visible-Range VRVP (240 rows default + VAH/VAL/POC),
 * Ichimoku Cloud, Bollinger Bands, Keltner Channels, Session VWAP (±1σ/±2σ),
 * Candles/HeikinAshi/Hollow/Line, Parabolic SAR, Supertrend, All EMAs & SMAs,
 * All 15 Drawing Geometries + Live Preview + Touch Handles, Price Alerts, Mark Line & Crosshair.
 */
fun DrawScope.drawMainPricePane(
    bundle: ChartBundleDto,
    candles: List<CandleDto>,
    proj: ChartProjection,
    priceTicks: List<PriceAxisTick>,
    timeTicks: List<TimeAxisTick>,
    vrvp: DynamicVrvpResult?,
    candleStyle: CandleStyleMode,
    palette: OmaPalette,
    drawings: List<DrawingDto>,
    selectedDrawingId: String?,
    draftPreview: DrawingDraftPreview?,
    crosshairIdx: Int?,
    crosshairPrice: Double?,
    decimals: Int,
) {
    val n = candles.size
    if (n == 0) return

    val plotW = size.width
    val plotH = size.height
    val i0 = floor(proj.visStart).toInt().coerceIn(0, n - 1)
    val i1 = ceil(proj.visStart + proj.visCount).toInt().coerceIn(0, n - 1)
    val cfg = bundle.indicators

    // 1. Configurable TradingView chart background grid lines synced 1:1 with nice Y/X axis ticks
    val gridMode = cfg.gridMode
    val gridAlpha = (cfg.gridOpacity * 0.65f).coerceIn(0.08f, 1.0f)
    val gridBase = if (palette.isLight) Color(0xFFD7D0E4) else Color(0xFF33284A)
    val gridCol = gridBase.copy(alpha = gridAlpha)
    val majorGridCol = gridBase.copy(alpha = (gridAlpha * 1.35f).coerceAtMost(0.95f))
    if (gridMode == "both" || gridMode == "horizontal") {
        for (tick in priceTicks) {
            drawLine(
                color = if (tick.isMajor) majorGridCol else gridCol,
                start = Offset(0f, tick.yPx),
                end = Offset(plotW, tick.yPx),
                strokeWidth = if (tick.isMajor) 1.25f else 1.0f,
            )
        }
    }
    if (gridMode == "both" || gridMode == "vertical") {
        for (tick in timeTicks) {
            drawLine(
                color = if (tick.isMajor) majorGridCol.copy(alpha = (gridAlpha * 1.15f).coerceAtMost(0.9f))
                else gridCol.copy(alpha = gridAlpha * 0.85f),
                start = Offset(tick.xPx, 0f),
                end = Offset(tick.xPx, plotH),
                strokeWidth = if (tick.isMajor) 1.2f else 1.0f,
            )
        }
    }

    // 2. Bottom Volume Histogram Overlay (when enabled)
    if (cfg.showVolumeBars) {
        var maxVol = 0.0
        for (i in i0..i1) {
            val v = candles[i].globalVolume ?: candles[i].volume
            if (v > maxVol) maxVol = v
        }
        if (maxVol > 0.0) {
            val maxVolH = plotH * 0.16f
            val pxPerBar = (plotW / proj.visCount).toFloat()
            val barW = (pxPerBar * 0.68f).coerceIn(1.5f, 18f)
            for (i in i0..i1) {
                val c = candles[i]
                val v = c.globalVolume ?: c.volume
                if (v <= 0.0) continue
                val h = ((v / maxVol) * maxVolH).toFloat().coerceAtLeast(1.5f)
                val x = proj.idxToX(i.toDouble())
                val col = if (c.close >= c.open) palette.up.copy(alpha = 0.22f) else palette.down.copy(alpha = 0.22f)
                drawRect(col, Offset(x - barW * 0.5f, plotH - h), Size(barW, h))
            }
        }
    }

    // 3. Dynamic Visible-Range VRVP (updates live at 60/120fps on every pan/zoom!)
    if (cfg.vrvp.enabled && vrvp != null && vrvp.maxBinVolume > 0.0) {
        val maxW = plotW * (cfg.vrvp.widthPct.coerceIn(10f, 50f) / 100f)
        val rightSide = cfg.vrvp.rightSide
        val baseOpacity = cfg.vrvp.opacity.coerceIn(0.15f, 1.0f)
        val upCol = palette.vrvpUp
        val dnCol = palette.vrvpDown
        val pocCol = Color(parseHexColor(cfg.vrvp.pocColor, 0xFFEF4444))
        val vaCol = Color(parseHexColor(cfg.vrvp.vaColor, 0xFFC084FC))

        for (bin in vrvp.bins) {
            if (bin.totalVolume <= 0.0) continue
            val yt = proj.priceToY(bin.priceHigh).coerceIn(0f, plotH)
            val yb = proj.priceToY(bin.priceLow).coerceIn(0f, plotH)
            val rh = max(1.1f, yb - yt - 0.5f)
            val tw = ((bin.totalVolume / vrvp.maxBinVolume) * maxW).toFloat()
            val alpha = if (bin.inValueArea) baseOpacity else baseOpacity * 0.34f
            val xStart = if (rightSide) plotW - tw else 0f

            when (cfg.vrvp.mode) {
                "total" -> {
                    drawRect(upCol.copy(alpha = alpha), Offset(xStart, yt), Size(tw, rh))
                }
                "delta" -> {
                    val deltaCol = if (bin.upVolume >= bin.downVolume) palette.up else palette.down
                    drawRect(deltaCol.copy(alpha = alpha), Offset(xStart, yt), Size(tw, rh))
                }
                else -> {
                    val upFrac = (bin.upVolume / bin.totalVolume).toFloat().coerceIn(0f, 1f)
                    val upW = tw * upFrac
                    val dnW = max(0f, tw - upW)
                    if (dnW > 0.4f) {
                        drawRect(dnCol.copy(alpha = alpha), Offset(xStart, yt), Size(dnW, rh))
                    }
                    if (upW > 0.4f) {
                        drawRect(upCol.copy(alpha = alpha), Offset(xStart + dnW, yt), Size(upW, rh))
                    }
                }
            }
        }
        if (cfg.vrvp.showValueAreaLines) {
            val dash = PathEffect.dashPathEffect(floatArrayOf(8f, 6f), 0f)
            val yVah = proj.priceToY(vrvp.vahPrice)
            val yVal = proj.priceToY(vrvp.valPrice)
            if (yVah in 0f..plotH) drawLine(vaCol.copy(alpha = 0.7f), Offset(0f, yVah), Offset(plotW, yVah), 1.5f, pathEffect = dash)
            if (yVal in 0f..plotH) drawLine(vaCol.copy(alpha = 0.7f), Offset(0f, yVal), Offset(plotW, yVal), 1.5f, pathEffect = dash)
        }
        if (cfg.vrvp.showPoc) {
            val yPoc = proj.priceToY(vrvp.pocPrice)
            if (yPoc in 0f..plotH) {
                drawLine(pocCol, Offset(0f, yPoc), Offset(plotW, yPoc), strokeWidth = 2.0f)
            }
        }
    }

    fun drawSeriesLine(series: List<Double?>, color: Color, width: Float, dashed: Boolean = false, iEndOverride: Int = i1) {
        if (series.isEmpty()) return
        val path = Path()
        var started = false
        val endIdx = min(iEndOverride, series.lastIndex)
        for (i in i0..endIdx) {
            val v = series[i] ?: continue
            val x = proj.idxToX(i.toDouble())
            val y = proj.priceToY(v)
            if (!started) {
                path.moveTo(x, y)
                started = true
            } else {
                path.lineTo(x, y)
            }
        }
        if (started) {
            val fx = if (dashed) PathEffect.dashPathEffect(floatArrayOf(8f, 6f), 0f) else null
            drawPath(path, color, style = Stroke(width = width, pathEffect = fx))
        }
    }

    // 4. Ichimoku Cloud (behind candles)
    if (cfg.ichimoku.enabled && bundle.ichimoku.spanA.isNotEmpty()) {
        val sa = bundle.ichimoku.spanA
        val sb = bundle.ichimoku.spanB
        val cloudEnd = min(ceil(proj.visStart + proj.visCount).toInt(), min(sa.lastIndex, sb.lastIndex))
        for (i in (i0 + 1)..cloudEnd) {
            val a0 = sa[i - 1] ?: continue
            val b0 = sb[i - 1] ?: continue
            val a1 = sa[i] ?: continue
            val b1 = sb[i] ?: continue
            val x0 = proj.idxToX((i - 1).toDouble())
            val x1 = proj.idxToX(i.toDouble())
            val quad = Path().apply {
                moveTo(x0, proj.priceToY(a0))
                lineTo(x1, proj.priceToY(a1))
                lineTo(x1, proj.priceToY(b1))
                lineTo(x0, proj.priceToY(b0))
                close()
            }
            val bull = (a0 + a1) >= (b0 + b1)
            drawPath(quad, if (bull) palette.up.copy(alpha = 0.14f) else palette.down.copy(alpha = 0.14f))
        }
        drawSeriesLine(sa, palette.up.copy(alpha = 0.65f), 1.4f, iEndOverride = cloudEnd)
        drawSeriesLine(sb, palette.down.copy(alpha = 0.65f), 1.4f, iEndOverride = cloudEnd)
        drawSeriesLine(bundle.ichimoku.tenkan, Color(0xFF38BDF8), 1.8f)
        drawSeriesLine(bundle.ichimoku.kijun, Color(0xFFEF4444), 1.8f)
        drawSeriesLine(bundle.ichimoku.chikou, Color(0xFFA78BFA).copy(alpha = 0.6f), 1.5f)
    }

    // 5. Bollinger Bands
    if (cfg.bollinger.enabled && bundle.bollinger.upper.isNotEmpty()) {
        val bbCol = Color(parseHexColor(cfg.bollinger.color, 0xFFA78BFA))
        val upper = bundle.bollinger.upper
        val lower = bundle.bollinger.lower
        for (i in (i0 + 1)..min(i1, min(upper.lastIndex, lower.lastIndex))) {
            val u0 = upper[i - 1] ?: continue
            val l0 = lower[i - 1] ?: continue
            val u1 = upper[i] ?: continue
            val l1 = lower[i] ?: continue
            val x0 = proj.idxToX((i - 1).toDouble())
            val x1 = proj.idxToX(i.toDouble())
            val band = Path().apply {
                moveTo(x0, proj.priceToY(u0))
                lineTo(x1, proj.priceToY(u1))
                lineTo(x1, proj.priceToY(l1))
                lineTo(x0, proj.priceToY(l0))
                close()
            }
            drawPath(band, bbCol.copy(alpha = 0.08f))
        }
        drawSeriesLine(upper, bbCol.copy(alpha = 0.85f), 2.0f)
        drawSeriesLine(bundle.bollinger.basis, bbCol.copy(alpha = 0.55f), 1.6f, dashed = true)
        drawSeriesLine(lower, bbCol.copy(alpha = 0.85f), 2.0f)
    }

    // 6. Keltner Channels
    if (cfg.keltner.enabled && bundle.keltner.upper.isNotEmpty()) {
        val kcCol = Color(parseHexColor(cfg.keltner.color, 0xFF38BDF8))
        drawSeriesLine(bundle.keltner.upper, kcCol.copy(alpha = 0.8f), 1.8f)
        drawSeriesLine(bundle.keltner.basis, kcCol.copy(alpha = 0.5f), 1.4f, dashed = true)
        drawSeriesLine(bundle.keltner.lower, kcCol.copy(alpha = 0.8f), 1.8f)
    }

    // 7. Session VWAP (±1σ / ±2σ)
    if (cfg.vwap.enabled && bundle.vwap.vwap.isNotEmpty()) {
        val vwCol = Color(parseHexColor(cfg.vwap.color, 0xFFF59E0B))
        drawSeriesLine(bundle.vwap.vwap, vwCol, 2.4f)
        if (cfg.vwap.showBands) {
            drawSeriesLine(bundle.vwap.upper1, vwCol.copy(alpha = 0.48f), 1.4f, dashed = true)
            drawSeriesLine(bundle.vwap.lower1, vwCol.copy(alpha = 0.48f), 1.4f, dashed = true)
            drawSeriesLine(bundle.vwap.upper2, vwCol.copy(alpha = 0.28f), 1.2f, dashed = true)
            drawSeriesLine(bundle.vwap.lower2, vwCol.copy(alpha = 0.28f), 1.2f, dashed = true)
        }
    }

    // 8. Price Bars (Candles / Heikin Ashi / Hollow / Line)
    val pxPerBar = (plotW / proj.visCount).toFloat()
    val bodyW = (pxPerBar * 0.72f).coerceIn(2f, 24f)
    if (candleStyle == CandleStyleMode.LINE) {
        val linePath = Path()
        var started = false
        for (i in i0..i1) {
            val x = proj.idxToX(i.toDouble())
            val y = proj.priceToY(candles[i].close)
            if (!started) {
                linePath.moveTo(x, y)
                started = true
            } else {
                linePath.lineTo(x, y)
            }
        }
        if (started) drawPath(linePath, palette.accent, style = Stroke(width = 3.0f))
    } else {
        for (i in i0..i1) {
            val b = candles[i]
            val x = proj.idxToX(i.toDouble())
            val isBull = b.close >= b.open
            val col = if (isBull) palette.up else palette.down
            drawLine(col, Offset(x, proj.priceToY(b.high)), Offset(x, proj.priceToY(b.low)), strokeWidth = 1.6f)
            val yO = proj.priceToY(b.open)
            val yC = proj.priceToY(b.close)
            val top = min(yO, yC)
            val bh = max(2f, abs(yO - yC))
            if (candleStyle == CandleStyleMode.HOLLOW && isBull) {
                drawRect(palette.bg, Offset(x - bodyW * 0.5f, top), Size(bodyW, bh))
                drawRect(col, Offset(x - bodyW * 0.5f, top), Size(bodyW, bh), style = Stroke(width = 1.8f))
            } else {
                drawRect(col, Offset(x - bodyW * 0.5f, top), Size(bodyW, bh))
            }
        }
    }

    // 9. Parabolic SAR
    if (cfg.psar.enabled && bundle.psar.isNotEmpty()) {
        for (i in i0..min(i1, bundle.psar.lastIndex)) {
            val pt = bundle.psar[i] ?: continue
            drawCircle(
                color = if (pt.uptrend) palette.up else palette.down,
                radius = (pxPerBar * 0.22f).coerceIn(2.5f, 5.5f),
                center = Offset(proj.idxToX(i.toDouble()), proj.priceToY(pt.price)),
            )
        }
    }

    // 10. Supertrend
    if (cfg.supertrend.enabled && bundle.supertrend.line.isNotEmpty()) {
        val stLine = bundle.supertrend.line
        val stBull = bundle.supertrend.bullish
        for (i in (i0 + 1)..min(i1, stLine.lastIndex)) {
            val prev = stLine[i - 1] ?: continue
            val cur = stLine[i] ?: continue
            val bull = stBull.getOrNull(i) ?: true
            val prevBull = stBull.getOrNull(i - 1) ?: bull
            if (bull == prevBull) {
                drawLine(
                    if (bull) palette.up else palette.down,
                    Offset(proj.idxToX((i - 1).toDouble()), proj.priceToY(prev)),
                    Offset(proj.idxToX(i.toDouble()), proj.priceToY(cur)),
                    strokeWidth = 2.6f,
                )
            }
        }
    }

    // 11. All Configured EMAs & SMAs
    for (ema in bundle.emas) {
        if (!ema.visible || ema.values.isEmpty()) continue
        val col = if (ema.color.equals("#FFFFFF", ignoreCase = true)) {
            palette.emaSlow
        } else {
            Color(parseHexColor(ema.color, 0xFFEF4444))
        }
        drawSeriesLine(ema.values, col, (ema.lineWidth * 1.45f).coerceIn(1.8f, 6f))
    }
    for (sma in bundle.smas) {
        if (!sma.visible || sma.values.isEmpty()) continue
        val col = Color(parseHexColor(sma.color, 0xFFF59E0B))
        drawSeriesLine(sma.values, col, (sma.lineWidth * 1.45f).coerceIn(1.8f, 6f))
    }

    // 12. Armed Price Alerts Dashed Guide Lines
    for (alert in bundle.alerts) {
        if (!alert.isArmed()) continue
        val priceVal = alert.priceTargetValue() ?: continue
        val y = proj.priceToY(priceVal)
        if (y in 0f..plotH) {
            drawLine(
                Color(0xFFF59E0B),
                Offset(0f, y),
                Offset(plotW, y),
                strokeWidth = 1.6f,
                pathEffect = PathEffect.dashPathEffect(floatArrayOf(10f, 8f), 0f),
            )
            val lbl = if (alert.name.isNotBlank()) "ALM · ${alert.name}" else "ALARM ${formatPrice(priceVal, decimals)}"
            drawCanvasLabel(
                text = lbl,
                x = 14f,
                y = (y - 8f).coerceAtLeast(32f),
                textColor = Color(0xFFF59E0B),
                bgColor = palette.surface.copy(alpha = 0.88f),
                textSizePx = 11.sp.toPx(),
            )
        }
    }

    // 13. All Placed SQLite Drawings (All 15 Geometries + Touch Handles)
    for (d in drawings) {
        if (!d.visible || d.deleted) continue
        val selected = d.id == selectedDrawingId
        drawSingleDrawing(d, proj, palette, decimals, selected)
    }

    // 14. Active Drawing Placement Rubber-Band Preview
    if (draftPreview != null) {
        drawDraftPreview(draftPreview, proj, palette, decimals)
    }

    // 15. Live Mark Price Dashed Guide Line
    val lastBar = candles.lastOrNull()
    if (cfg.showMarkLine && lastBar != null) {
        val yLast = proj.priceToY(lastBar.close)
        if (yLast in 0f..plotH) {
            val col = if (lastBar.close >= lastBar.open) palette.up else palette.down
            drawLine(
                col.copy(alpha = 0.72f),
                Offset(0f, yLast),
                Offset(plotW, yLast),
                strokeWidth = 1.6f,
                pathEffect = PathEffect.dashPathEffect(floatArrayOf(8f, 6f), 0f),
            )
        }
    }

    // 16. Precision Crosshair (Long-Press Scrub)
    if (crosshairIdx != null && crosshairPrice != null) {
        val cx = proj.idxToX(crosshairIdx.toDouble())
        val cy = proj.priceToY(crosshairPrice)
        val dash = PathEffect.dashPathEffect(floatArrayOf(8f, 6f), 0f)
        drawLine(palette.textMuted.copy(alpha = 0.78f), Offset(cx, 0f), Offset(cx, plotH), 1.5f, pathEffect = dash)
        drawLine(palette.textMuted.copy(alpha = 0.78f), Offset(0f, cy), Offset(plotW, cy), 1.5f, pathEffect = dash)
        drawCircle(palette.accent, radius = 6f, center = Offset(cx, cy), style = Stroke(width = 2.4f))
    }
}

private fun DrawScope.drawSingleDrawing(
    d: DrawingDto,
    proj: ChartProjection,
    palette: OmaPalette,
    decimals: Int,
    selected: Boolean,
) {
    val g = d.geometry
    val kind = g["kind"]?.jsonPrimitive?.content ?: return
    val col = Color(parseHexColor(d.color, 0xFFC084FC))
    val sw = (d.lineWidth * 1.5f).coerceIn(1.6f, 8f) + if (selected) 1.0f else 0f
    val fx = linePathEffect(d.lineStyle)
    val plotW = size.width
    val plotH = size.height

    when (kind) {
        "h-line" -> {
            val p = g["price"]?.jsonPrimitive?.doubleOrNull ?: return
            val y = proj.priceToY(p)
            if (y in -10f..(plotH + 10f)) {
                drawLine(col, Offset(0f, y), Offset(plotW, y), strokeWidth = sw, pathEffect = fx)
            }
        }
        "h-ray" -> {
            val p1 = g.readPt("p1") ?: return
            val x1 = proj.timeToX(p1.time)
            val y1 = proj.priceToY(p1.price)
            if (y1 in -10f..(plotH + 10f)) {
                drawLine(col, Offset(x1, y1), Offset(plotW, y1), strokeWidth = sw, pathEffect = fx)
            }
        }
        "v-line" -> {
            val t = g["time"]?.jsonPrimitive?.longOrNull ?: return
            val x = proj.timeToX(t)
            if (x in -10f..(plotW + 10f)) {
                drawLine(col, Offset(x, 0f), Offset(x, plotH), strokeWidth = sw, pathEffect = fx)
            }
        }
        "trendline", "ray", "extended" -> {
            val p1 = g.readPt("p1") ?: return
            val p2 = g.readPt("p2") ?: return
            val extL = kind == "extended" || (g["extend_left"]?.jsonPrimitive?.booleanOrNull == true)
            val extR = kind == "ray" || kind == "extended" || (g["extend_right"]?.jsonPrimitive?.booleanOrNull == true)
            val clipped = clipRayToViewport(
                proj.timeToX(p1.time),
                proj.priceToY(p1.price),
                proj.timeToX(p2.time),
                proj.priceToY(p2.price),
                plotW,
                plotH,
                extendLeft = extL,
                extendRight = extR,
            ) ?: return
            drawLine(col, clipped.first, clipped.second, strokeWidth = sw, pathEffect = fx)
        }
        "channel" -> {
            val p1 = g.readPt("p1") ?: return
            val p2 = g.readPt("p2") ?: return
            val p3 = g.readPt("p3") ?: return
            val x1 = proj.timeToX(p1.time); val y1 = proj.priceToY(p1.price)
            val x2 = proj.timeToX(p2.time); val y2 = proj.priceToY(p2.price)
            val x3 = proj.timeToX(p3.time); val y3 = proj.priceToY(p3.price)
            val dx = x3 - x1; val dy = y3 - y1
            val fillPath = Path().apply {
                moveTo(x1, y1); lineTo(x2, y2); lineTo(x2 + dx, y2 + dy); lineTo(x1 + dx, y1 + dy); close()
            }
            drawPath(fillPath, col.copy(alpha = 0.14f))
            drawLine(col, Offset(x1, y1), Offset(x2, y2), strokeWidth = sw, pathEffect = fx)
            drawLine(col, Offset(x1 + dx, y1 + dy), Offset(x2 + dx, y2 + dy), strokeWidth = sw, pathEffect = fx)
            drawLine(
                col.copy(alpha = 0.55f),
                Offset(x1 + dx * 0.5f, y1 + dy * 0.5f),
                Offset(x2 + dx * 0.5f, y2 + dy * 0.5f),
                strokeWidth = 1.4f,
                pathEffect = PathEffect.dashPathEffect(floatArrayOf(8f, 6f), 0f),
            )
        }
        "rect" -> {
            val p1 = g.readPt("p1") ?: return
            val p2 = g.readPt("p2") ?: return
            val x1 = proj.timeToX(p1.time); val y1 = proj.priceToY(p1.price)
            val x2 = proj.timeToX(p2.time); val y2 = proj.priceToY(p2.price)
            val tl = Offset(min(x1, x2), min(y1, y2))
            val sz = Size(abs(x2 - x1), abs(y2 - y1))
            drawRect(col.copy(alpha = 0.16f), tl, sz)
            drawRect(col, tl, sz, style = Stroke(width = sw, pathEffect = fx))
            val midY = tl.y + sz.height * 0.5f
            drawLine(
                col.copy(alpha = 0.5f),
                Offset(tl.x, midY),
                Offset(tl.x + sz.width, midY),
                1.3f,
                pathEffect = PathEffect.dashPathEffect(floatArrayOf(6f, 6f), 0f),
            )
        }
        "fib" -> {
            val p1 = g.readPt("p1") ?: return
            val p2 = g.readPt("p2") ?: return
            val x1 = proj.timeToX(p1.time)
            val x2 = proj.timeToX(p2.time)
            val leftX = min(x1, x2)
            val rightX = if (g["extend_right"]?.jsonPrimitive?.booleanOrNull == true) plotW else max(x1, x2)
            val spanP = p1.price - p2.price
            val levels = g["levels"]?.jsonArray
            val pairs: List<Pair<Double, Color>> = if (levels != null && levels.isNotEmpty()) {
                levels.mapNotNull { el ->
                    val o = el.jsonObject
                    if (o["enabled"]?.jsonPrimitive?.booleanOrNull == false) return@mapNotNull null
                    val r = o["ratio"]?.jsonPrimitive?.doubleOrNull ?: return@mapNotNull null
                    val c = Color(parseHexColor(o["color"]?.jsonPrimitive?.content ?: d.color))
                    r to c
                }
            } else {
                listOf(0.0, 0.236, 0.382, 0.5, 0.618, 0.786, 1.0).map { it to col }
            }
            for ((ratio, lCol) in pairs) {
                val lvP = p2.price + spanP * ratio
                val y = proj.priceToY(lvP)
                if (y !in -20f..(plotH + 20f)) continue
                drawLine(lCol.copy(alpha = 0.85f), Offset(leftX, y), Offset(rightX, y), strokeWidth = 1.8f)
                drawCanvasLabel(
                    text = "%.3f (%s)".format(ratio, formatPrice(lvP, decimals)),
                    x = leftX + 8f,
                    y = y - 6f,
                    textColor = lCol,
                    textSizePx = 11.sp.toPx(),
                )
            }
            drawLine(
                col.copy(alpha = 0.45f),
                Offset(x1, proj.priceToY(p1.price)),
                Offset(x2, proj.priceToY(p2.price)),
                strokeWidth = 1.4f,
                pathEffect = PathEffect.dashPathEffect(floatArrayOf(6f, 6f), 0f),
            )
        }
        "long-pos", "short-pos" -> {
            val entry = g.readPt("entry") ?: return
            val stop = g["stop_price"]?.jsonPrimitive?.doubleOrNull ?: return
            val target = g["target_price"]?.jsonPrimitive?.doubleOrNull ?: return
            val endT = g["end_time"]?.jsonPrimitive?.longOrNull ?: (entry.time + proj.safeStepSec * 12L)
            val x1 = proj.timeToX(entry.time)
            val x2 = proj.timeToX(endT)
            val leftX = min(x1, x2)
            val width = max(24f, abs(x2 - x1))
            val yE = proj.priceToY(entry.price)
            val yT = proj.priceToY(target)
            val yS = proj.priceToY(stop)
            drawRect(palette.up.copy(alpha = 0.22f), Offset(leftX, min(yE, yT)), Size(width, abs(yE - yT)))
            drawRect(palette.down.copy(alpha = 0.22f), Offset(leftX, min(yE, yS)), Size(width, abs(yE - yS)))
            drawLine(palette.up, Offset(leftX, yT), Offset(leftX + width, yT), 2f)
            drawLine(palette.down, Offset(leftX, yS), Offset(leftX + width, yS), 2f)
            drawLine(palette.text, Offset(leftX, yE), Offset(leftX + width, yE), 2f)
            val reward = abs(target - entry.price)
            val risk = abs(entry.price - stop).coerceAtLeast(1e-9)
            val rr = reward / risk
            val label = "${if (kind == "long-pos") "LONG" else "SHORT"} R:R %.2f".format(rr)
            drawCanvasLabel(
                text = label,
                x = leftX + 10f,
                y = yE - 10f,
                textColor = palette.text,
                bgColor = palette.surface.copy(alpha = 0.90f),
                textSizePx = 11.5.sp.toPx(),
            )
        }
        "measure" -> {
            val p1 = g.readPt("p1") ?: return
            val p2 = g.readPt("p2") ?: return
            val x1 = proj.timeToX(p1.time); val y1 = proj.priceToY(p1.price)
            val x2 = proj.timeToX(p2.time); val y2 = proj.priceToY(p2.price)
            val up = p2.price >= p1.price
            val mCol = if (up) palette.up else palette.down
            val tl = Offset(min(x1, x2), min(y1, y2))
            val sz = Size(abs(x2 - x1), abs(y2 - y1))
            drawRect(mCol.copy(alpha = 0.16f), tl, sz)
            drawRect(mCol, tl, sz, style = Stroke(width = 1.8f))
            val dp = p2.price - p1.price
            val pct = if (p1.price > 0.0) (dp / p1.price) * 100.0 else 0.0
            val bars = abs((p2.time - p1.time) / proj.safeStepSec)
            drawCanvasLabel(
                text = "${formatPrice(abs(dp), decimals)} (${formatSignedPct(pct)}) · ${bars}b",
                x = tl.x + 10f,
                y = (tl.y - 10f).coerceAtLeast(34f),
                textColor = Color.White,
                bgColor = mCol.copy(alpha = 0.92f),
                textSizePx = 11.5.sp.toPx(),
            )
        }
        "brush" -> {
            val arr = g["points"]?.jsonArray ?: return
            if (arr.size < 2) return
            val path = Path()
            var started = false
            for (el in arr) {
                val o = el.jsonObject
                val t = o["time"]?.jsonPrimitive?.longOrNull ?: continue
                val p = o["price"]?.jsonPrimitive?.doubleOrNull ?: continue
                val x = proj.timeToX(t); val y = proj.priceToY(p)
                if (!started) { path.moveTo(x, y); started = true } else path.lineTo(x, y)
            }
            if (started) drawPath(path, col, style = Stroke(width = sw + 1f))
        }
        "text" -> {
            val pt = g.readPt("point") ?: return
            val txt = g["text"]?.jsonPrimitive?.content ?: "Note"
            drawCanvasLabel(
                text = txt,
                x = proj.timeToX(pt.time),
                y = proj.priceToY(pt.price),
                textColor = col,
                bgColor = palette.surface.copy(alpha = 0.88f),
                textSizePx = 13.sp.toPx(),
            )
        }
    }

    // Draw big, finger-friendly circular control handles when selected!
    if (selected) {
        val handles = extractDrawingHandles(d, proj)
        for (h in handles) {
            val hCol = when (h.kind) {
                HandleKind.TARGET -> palette.up
                HandleKind.STOP -> palette.down
                else -> palette.accent
            }
            drawCircle(hCol.copy(alpha = 0.28f), radius = 22f, center = h.screen)
            drawCircle(palette.bg, radius = 11f, center = h.screen)
            drawCircle(hCol, radius = 11f, center = h.screen, style = Stroke(width = 3.6f))
        }
    }
}

private fun DrawScope.drawDraftPreview(
    draft: DrawingDraftPreview,
    proj: ChartProjection,
    palette: OmaPalette,
    decimals: Int,
) {
    val col = palette.accent
    val x1 = proj.timeToX(draft.p1.time); val y1 = proj.priceToY(draft.p1.price)
    val x2 = proj.timeToX(draft.p2.time); val y2 = proj.priceToY(draft.p2.price)
    val dash = PathEffect.dashPathEffect(floatArrayOf(10f, 8f), 0f)
    when (draft.tool) {
        MobileDrawingTool.HLINE -> drawLine(col, Offset(0f, y2), Offset(size.width, y2), 2.5f, pathEffect = dash)
        MobileDrawingTool.HRAY -> drawLine(col, Offset(x2, y2), Offset(size.width, y2), 2.5f, pathEffect = dash)
        MobileDrawingTool.VLINE -> drawLine(col, Offset(x2, 0f), Offset(x2, size.height), 2.5f, pathEffect = dash)
        MobileDrawingTool.BRUSH -> {
            val pts = draft.brushPoints
            if (pts.size >= 2) {
                val p = Path()
                p.moveTo(proj.timeToX(pts[0].time), proj.priceToY(pts[0].price))
                for (i in 1 until pts.size) p.lineTo(proj.timeToX(pts[i].time), proj.priceToY(pts[i].price))
                drawPath(p, col, style = Stroke(width = 3.2f))
            }
        }
        MobileDrawingTool.RECT, MobileDrawingTool.FIB, MobileDrawingTool.MEASURE -> {
            val tl = Offset(min(x1, x2), min(y1, y2))
            val sz = Size(abs(x2 - x1), abs(y2 - y1))
            drawRect(col.copy(alpha = 0.14f), tl, sz)
            drawRect(col, tl, sz, style = Stroke(width = 2.2f, pathEffect = dash))
            if (draft.tool == MobileDrawingTool.MEASURE) {
                val dp = draft.p2.price - draft.p1.price
                val pct = if (draft.p1.price > 0.0) (dp / draft.p1.price) * 100.0 else 0.0
                drawCanvasLabel(
                    "${formatPrice(abs(dp), decimals)} (${formatSignedPct(pct)})",
                    tl.x + 10f,
                    (tl.y - 10f).coerceAtLeast(34f),
                    Color.White,
                    col.copy(alpha = 0.92f),
                    11.5.sp.toPx(),
                )
            }
        }
        else -> {
            drawLine(col, Offset(x1, y1), Offset(x2, y2), 2.6f, pathEffect = dash)
            if (draft.tool == MobileDrawingTool.CHANNEL && draft.p3 != null) {
                val x3 = proj.timeToX(draft.p3.time); val y3 = proj.priceToY(draft.p3.price)
                val dx = x3 - x1; val dy = y3 - y1
                drawLine(col, Offset(x1 + dx, y1 + dy), Offset(x2 + dx, y2 + dy), 2.4f, pathEffect = dash)
            }
        }
    }
    drawCircle(col, 9f, Offset(x1, y1))
    drawCircle(col, 9f, Offset(x2, y2), style = Stroke(width = 3f))
}

// ==================== ALL 8 OSCILLATOR SUB-PANE RENDERERS ====================

fun DrawScope.drawVmcPane(bundle: ChartBundleDto, visStart: Double, visCount: Double) {
    val bars = bundle.vmc.bars
    val n = bars.size
    if (n == 0) return

    val plotW = size.width
    val plotH = size.height
    val i0 = floor(visStart).toInt().coerceIn(0, n - 1)
    val i1 = ceil(visStart + visCount).toInt().coerceIn(0, n - 1)
    val yMin = -114.0
    val yMax = 130.0

    fun idxToX(idx: Double): Float = (((idx - visStart) / visCount) * plotW).toFloat()
    fun vToY(v: Double): Float = ((1.0 - (v.coerceIn(yMin, yMax) - yMin) / (yMax - yMin)) * plotH).toFloat()
    val yZero = vToY(0.0)

    drawLine(Color(0xFFF8FAFC), Offset(0f, vToY(100.0)), Offset(plotW, vToY(100.0)), strokeWidth = 2.4f)
    drawLine(Color(0x557C6F99), Offset(0f, vToY(60.0)), Offset(plotW, vToY(60.0)), strokeWidth = 1.1f)
    drawLine(Color(0x557C6F99), Offset(0f, vToY(-60.0)), Offset(plotW, vToY(-60.0)), strokeWidth = 1.1f)
    val dash = PathEffect.dashPathEffect(floatArrayOf(6f, 6f), 0f)
    drawLine(Color(0x447C6F99), Offset(0f, vToY(53.0)), Offset(plotW, vToY(53.0)), strokeWidth = 1f, pathEffect = dash)
    drawLine(Color(0x447C6F99), Offset(0f, vToY(-53.0)), Offset(plotW, vToY(-53.0)), strokeWidth = 1f, pathEffect = dash)
    drawLine(Color(0x559F92B5), Offset(0f, yZero), Offset(plotW, yZero), strokeWidth = 1.1f)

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

    fun drawFilledWave(extract: (VmcBarDto) -> Double?, posCol: Color, negCol: Color) {
        var prevX = 0f
        var prevV: Double? = null
        for (i in i0..i1) {
            val v = extract(bars[i]) ?: continue
            val x = idxToX(i.toDouble())
            val pv = prevV
            if (pv != null) {
                val path = Path().apply {
                    moveTo(prevX, yZero); lineTo(prevX, vToY(pv)); lineTo(x, vToY(v)); lineTo(x, yZero); close()
                }
                drawPath(path, if ((v + pv) >= 0.0) posCol else negCol)
            }
            prevX = x; prevV = v
        }
    }

    fun drawLineWave(extract: (VmcBarDto) -> Double?, color: Color, width: Float) {
        val path = Path()
        var started = false
        for (i in i0..i1) {
            val v = extract(bars[i]) ?: continue
            val x = idxToX(i.toDouble()); val y = vToY(v)
            if (!started) { path.moveTo(x, y); started = true } else path.lineTo(x, y)
        }
        if (started) drawPath(path, color, style = Stroke(width = width))
    }

    drawFilledWave({ it.wt1 }, Color(0xD890BFF9), Color(0xD890BFF9))
    drawFilledWave({ it.wt2 }, Color(0xDA212E84), Color(0xDA212E84))
    drawFilledWave({ it.rsiMfi }, Color(0x9E3EE145), Color(0x9EFF3D2E))
    drawFilledWave({ it.wtVwap }, Color(0x94F1F5F9), Color(0x94F1F5F9))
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
    val path = Path()
    var started = false
    val plotW = size.width
    for (i in i0..min(i1, series.lastIndex)) {
        val v = series[i] ?: continue
        val x = (((i - visStart) / visCount) * plotW).toFloat()
        val y = vToY(v)
        if (!started) { path.moveTo(x, y); started = true } else path.lineTo(x, y)
    }
    if (started) drawPath(path, color, style = Stroke(width = width))
}

fun DrawScope.drawRsiPane(bundle: ChartBundleDto, visStart: Double, visCount: Double, palette: OmaPalette) {
    val n = bundle.rsiPane.rsi.size
    if (n == 0) return
    val i0 = floor(visStart).toInt().coerceIn(0, n - 1)
    val i1 = ceil(visStart + visCount).toInt().coerceIn(0, n - 1)
    fun vToY(v: Double): Float = ((1.0 - v.coerceIn(0.0, 100.0) / 100.0) * size.height).toFloat()
    drawRect(palette.accent.copy(alpha = 0.08f), Offset(0f, vToY(70.0)), Size(size.width, vToY(30.0) - vToY(70.0)))
    val dash = PathEffect.dashPathEffect(floatArrayOf(6f, 6f), 0f)
    drawLine(palette.border, Offset(0f, vToY(70.0)), Offset(size.width, vToY(70.0)), 1.2f, pathEffect = dash)
    drawLine(palette.border, Offset(0f, vToY(50.0)), Offset(size.width, vToY(50.0)), 1.0f, pathEffect = dash)
    drawLine(palette.border, Offset(0f, vToY(30.0)), Offset(size.width, vToY(30.0)), 1.2f, pathEffect = dash)
    drawOscLine(bundle.rsiPane.ma, i0, i1, visStart, visCount, ::vToY, Color(0xFFF59E0B), 1.8f)
    drawOscLine(bundle.rsiPane.rsi, i0, i1, visStart, visCount, ::vToY, palette.accent, 2.4f)
}

fun DrawScope.drawStochRsiPane(bundle: ChartBundleDto, visStart: Double, visCount: Double, palette: OmaPalette) {
    val n = bundle.stochRsi.k.size
    if (n == 0) return
    val i0 = floor(visStart).toInt().coerceIn(0, n - 1)
    val i1 = ceil(visStart + visCount).toInt().coerceIn(0, n - 1)
    fun vToY(v: Double): Float = ((1.0 - v.coerceIn(0.0, 100.0) / 100.0) * size.height).toFloat()
    val dash = PathEffect.dashPathEffect(floatArrayOf(6f, 6f), 0f)
    drawLine(palette.border, Offset(0f, vToY(80.0)), Offset(size.width, vToY(80.0)), 1.2f, pathEffect = dash)
    drawLine(palette.border, Offset(0f, vToY(20.0)), Offset(size.width, vToY(20.0)), 1.2f, pathEffect = dash)
    drawOscLine(bundle.stochRsi.k, i0, i1, visStart, visCount, ::vToY, Color(0xFF22D3EE), 2.1f)
    drawOscLine(bundle.stochRsi.d, i0, i1, visStart, visCount, ::vToY, Color(0xFFFB7185), 1.8f)
}

fun DrawScope.drawMacdPane(bundle: ChartBundleDto, visStart: Double, visCount: Double, palette: OmaPalette) {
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
    for (i in i0..i1) {
        val h = hist.getOrNull(i) ?: continue
        val x = (((i - visStart) / visCount) * size.width).toFloat()
        val y = vToY(h)
        val col = if (h >= 0.0) palette.up.copy(alpha = 0.68f) else palette.down.copy(alpha = 0.68f)
        drawRect(col, Offset(x - barW * 0.5f, min(y, yZero)), Size(barW, max(1.5f, abs(y - yZero))))
    }
    drawOscLine(sig, i0, i1, visStart, visCount, ::vToY, Color(0xFFF59E0B), 1.8f)
    drawOscLine(macd, i0, i1, visStart, visCount, ::vToY, palette.accent, 2.2f)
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

fun DrawScope.drawAtrPane(bundle: ChartBundleDto, visStart: Double, visCount: Double, palette: OmaPalette) {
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
    drawOscLine(atr, i0, i1, visStart, visCount, ::vToY, Color(0xFFF59E0B), 2.2f)
}

fun DrawScope.drawAdxPane(bundle: ChartBundleDto, visStart: Double, visCount: Double, palette: OmaPalette) {
    val n = bundle.adx.adx.size
    if (n == 0) return
    val i0 = floor(visStart).toInt().coerceIn(0, n - 1)
    val i1 = ceil(visStart + visCount).toInt().coerceIn(0, n - 1)
    fun vToY(v: Double): Float = ((1.0 - v.coerceIn(0.0, 100.0) / 100.0) * size.height).toFloat()
    val dash = PathEffect.dashPathEffect(floatArrayOf(6f, 6f), 0f)
    drawLine(palette.border, Offset(0f, vToY(25.0)), Offset(size.width, vToY(25.0)), 1.2f, pathEffect = dash)
    drawOscLine(bundle.adx.diPlus, i0, i1, visStart, visCount, ::vToY, palette.up, 1.8f)
    drawOscLine(bundle.adx.diMinus, i0, i1, visStart, visCount, ::vToY, palette.down, 1.8f)
    drawOscLine(bundle.adx.adx, i0, i1, visStart, visCount, ::vToY, palette.accent, 2.4f)
}

fun DrawScope.drawCvdPane(bundle: ChartBundleDto, visStart: Double, visCount: Double, palette: OmaPalette) {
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
    // Subtle delta bars at bottom
    var maxD = 1e-9
    for (i in i0..i1) maxD = max(maxD, abs(delta.getOrElse(i) { 0.0 }))
    val barW = ((size.width / visCount).toFloat() * 0.6f).coerceIn(1.5f, 14f)
    val base = size.height * 0.85f
    for (i in i0..i1) {
        val d = delta.getOrElse(i) { 0.0 }
        val h = ((abs(d) / maxD) * size.height * 0.25f).toFloat()
        val x = (((i - visStart) / visCount) * size.width).toFloat()
        val col = if (d >= 0.0) palette.up.copy(alpha = 0.45f) else palette.down.copy(alpha = 0.45f)
        drawRect(col, Offset(x - barW * 0.5f, if (d >= 0.0) base - h else base), Size(barW, max(1.5f, h)))
    }
    drawOscLine(cvd, i0, i1, visStart, visCount, ::vToY, palette.accent, 2.3f)
}
