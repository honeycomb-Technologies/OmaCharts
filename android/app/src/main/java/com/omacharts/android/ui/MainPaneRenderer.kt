package com.omacharts.android.ui

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.CandleDto
import com.omacharts.android.data.CandleStyleMode
import com.omacharts.android.data.ChartBundleDto
import com.omacharts.android.data.DrawingDto
import com.omacharts.android.data.DynamicVrvpResult
import com.omacharts.android.data.formatPrice
import com.omacharts.android.data.parseHexColor
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min

/**
 * Full TradingView-grade main price chart renderer:
 * Grid, Volume Bars, TradingView World-Anchored VRVP (Number of Rows / Ticks Per Row + VAH/VAL/POC),
 * Ichimoku Cloud, Bollinger Bands, Keltner Channels, Session VWAP (±1σ/±2σ),
 * Candles/HeikinAshi/Hollow/Line, Parabolic SAR, Supertrend, All EMAs & SMAs,
 * All 15 Drawing Geometries + Live Preview + Touch Handles, Price Alerts, Mark Line & Crosshair.
 *
 * Uses [ChartDrawCache] reusable `Path`/`Paint`/`PathEffect` instances to avoid per-frame Skia GC churn.
 */
fun DrawScope.drawMainPricePane(
    cache: ChartDrawCache,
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

    // 1. TradingView background grid lines synced 1:1 with nice Y/X axis ticks (using palette.grid)
    val gridMode = cfg.gridMode
    val gridAlpha = (cfg.gridOpacity * 0.85f).coerceIn(0.10f, 1.0f)
    val gridBase = if (palette.isLight) palette.border else palette.grid
    val gridCol = gridBase.copy(alpha = gridAlpha)
    val majorGridCol = palette.border.copy(alpha = (gridAlpha * 0.72f).coerceAtMost(0.95f))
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
                color = if (tick.isMajor) majorGridCol.copy(alpha = (gridAlpha * 0.65f).coerceAtMost(0.9f))
                else gridCol.copy(alpha = gridAlpha * 0.85f),
                start = Offset(tick.xPx, 0f),
                end = Offset(tick.xPx, plotH),
                strokeWidth = if (tick.isMajor) 1.2f else 1.0f,
            )
        }
    }

    // 2. Bottom Volume Histogram Overlay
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
            val bullVolCol = palette.up.copy(alpha = 0.22f)
            val bearVolCol = palette.down.copy(alpha = 0.22f)
            for (i in i0..i1) {
                val c = candles[i]
                val v = c.globalVolume ?: c.volume
                if (v <= 0.0) continue
                val h = ((v / maxVol) * maxVolH).toFloat().coerceAtLeast(1.5f)
                val x = proj.idxToX(i.toDouble())
                drawRect(if (c.close >= c.open) bullVolCol else bearVolCol, Offset(x - barW * 0.5f, plotH - h), Size(barW, h))
            }
        }
    }

    // 3. Dynamic Visible-Range VRVP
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
            val rawYt = proj.priceToY(bin.priceHigh)
            val rawYb = proj.priceToY(bin.priceLow)
            if (rawYb <= 0f || rawYt >= plotH) continue
            val yt = rawYt.coerceIn(0f, plotH)
            val yb = rawYb.coerceIn(0f, plotH)
            val spanPx = abs(yb - yt)
            val gap = when {
                spanPx > 6.0f -> 1.1f
                spanPx > 3.0f -> 0.5f
                else -> 0f
            }
            val rh = max(1.0f, spanPx - gap)
            val tw = ((bin.totalVolume / vrvp.maxBinVolume) * maxW).toFloat()
            val alpha = if (bin.inValueArea) baseOpacity else baseOpacity * 0.34f

            when (cfg.vrvp.mode) {
                "total" -> {
                    val xStart = if (rightSide) plotW - tw else 0f
                    if (tw > 0.4f) drawRect(upCol.copy(alpha = alpha), Offset(xStart, yt), Size(tw, rh))
                }
                "delta" -> {
                    val delta = bin.upVolume - bin.downVolume
                    val dw = ((abs(delta) / vrvp.maxAbsDelta) * maxW).toFloat().coerceAtLeast(0f)
                    val deltaCol = if (delta >= 0.0) palette.up else palette.down
                    val xStart = if (rightSide) plotW - dw else 0f
                    if (dw > 0.4f) drawRect(deltaCol.copy(alpha = alpha), Offset(xStart, yt), Size(dw, rh))
                }
                else -> {
                    val upFrac = (bin.upVolume / bin.totalVolume).toFloat().coerceIn(0f, 1f)
                    val upW = tw * upFrac
                    val dnW = max(0f, tw - upW)
                    if (rightSide) {
                        val xStart = plotW - tw
                        if (dnW > 0.4f) drawRect(dnCol.copy(alpha = alpha), Offset(xStart, yt), Size(dnW, rh))
                        if (upW > 0.4f) drawRect(upCol.copy(alpha = alpha), Offset(xStart + dnW, yt), Size(upW, rh))
                    } else {
                        if (upW > 0.4f) drawRect(upCol.copy(alpha = alpha), Offset(0f, yt), Size(upW, rh))
                        if (dnW > 0.4f) drawRect(dnCol.copy(alpha = alpha), Offset(upW, yt), Size(dnW, rh))
                    }
                }
            }
        }
        if (cfg.vrvp.showValueAreaLines) {
            val yVah = proj.priceToY(vrvp.vahPrice)
            val yVal = proj.priceToY(vrvp.valPrice)
            if (yVah in 0f..plotH) drawLine(vaCol.copy(alpha = 0.7f), Offset(0f, yVah), Offset(plotW, yVah), 1.5f, pathEffect = ChartDrawCache.DASH_8_6)
            if (yVal in 0f..plotH) drawLine(vaCol.copy(alpha = 0.7f), Offset(0f, yVal), Offset(plotW, yVal), 1.5f, pathEffect = ChartDrawCache.DASH_8_6)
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
        val path = cache.primaryPath
        path.rewind()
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
            val fx = if (dashed) ChartDrawCache.DASH_8_6 else null
            drawPath(path, color, style = Stroke(width = width, pathEffect = fx))
        }
    }

    // 4. Ichimoku Cloud (batched into 2 reusable Paths instead of N per-bar Path allocations)
    if (cfg.ichimoku.enabled && bundle.ichimoku.spanA.isNotEmpty()) {
        val sa = bundle.ichimoku.spanA
        val sb = bundle.ichimoku.spanB
        val cloudEnd = min(ceil(proj.visStart + proj.visCount).toInt(), min(sa.lastIndex, sb.lastIndex))
        val bullPath = cache.primaryPath.apply { rewind() }
        val bearPath = cache.secondaryPath.apply { rewind() }
        var hasBull = false
        var hasBear = false
        for (i in (i0 + 1)..cloudEnd) {
            val a0 = sa[i - 1] ?: continue
            val b0 = sb[i - 1] ?: continue
            val a1 = sa[i] ?: continue
            val b1 = sb[i] ?: continue
            val x0 = proj.idxToX((i - 1).toDouble())
            val x1 = proj.idxToX(i.toDouble())
            val bull = (a0 + a1) >= (b0 + b1)
            val target = if (bull) { hasBull = true; bullPath } else { hasBear = true; bearPath }
            target.moveTo(x0, proj.priceToY(a0))
            target.lineTo(x1, proj.priceToY(a1))
            target.lineTo(x1, proj.priceToY(b1))
            target.lineTo(x0, proj.priceToY(b0))
            target.close()
        }
        if (hasBull) drawPath(bullPath, palette.up.copy(alpha = 0.14f))
        if (hasBear) drawPath(bearPath, palette.down.copy(alpha = 0.14f))
        drawSeriesLine(sa, palette.up.copy(alpha = 0.65f), 1.4f, iEndOverride = cloudEnd)
        drawSeriesLine(sb, palette.down.copy(alpha = 0.65f), 1.4f, iEndOverride = cloudEnd)
        drawSeriesLine(bundle.ichimoku.tenkan, Color(0xFF38BDF8), 1.8f)
        drawSeriesLine(bundle.ichimoku.kijun, Color(0xFFEF4444), 1.8f)
        drawSeriesLine(bundle.ichimoku.chikou, Color(0xFFA78BFA).copy(alpha = 0.6f), 1.5f)
    }

    // 5. Bollinger Bands (single continuous polygon Path fill instead of N per-bar Path allocations)
    if (cfg.bollinger.enabled && bundle.bollinger.upper.isNotEmpty()) {
        val bbCol = Color(parseHexColor(cfg.bollinger.color, 0xFFA78BFA))
        val upper = bundle.bollinger.upper
        val lower = bundle.bollinger.lower
        val endIdx = min(i1, min(upper.lastIndex, lower.lastIndex))
        val fillPath = cache.primaryPath.apply { rewind() }
        var runStart = -1
        fun flushBandRun(start: Int, end: Int) {
            if (end <= start) return
            fillPath.moveTo(proj.idxToX(start.toDouble()), proj.priceToY(upper[start]!!))
            for (k in (start + 1)..end) {
                fillPath.lineTo(proj.idxToX(k.toDouble()), proj.priceToY(upper[k]!!))
            }
            for (k in end downTo start) {
                fillPath.lineTo(proj.idxToX(k.toDouble()), proj.priceToY(lower[k]!!))
            }
            fillPath.close()
        }
        for (i in i0..endIdx) {
            val valid = upper[i] != null && lower[i] != null
            if (valid) {
                if (runStart < 0) runStart = i
            } else if (runStart >= 0) {
                flushBandRun(runStart, i - 1)
                runStart = -1
            }
        }
        if (runStart >= 0) flushBandRun(runStart, endIdx)
        drawPath(fillPath, bbCol.copy(alpha = 0.08f))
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
        val linePath = cache.primaryPath.apply { rewind() }
        var started = false
        for (i in i0..i1) {
            val x = proj.idxToX(i.toDouble())
            val y = proj.priceToY(candles[i].close)
            if (!started) { linePath.moveTo(x, y); started = true } else linePath.lineTo(x, y)
        }
        if (started) drawPath(linePath, palette.accent, style = Stroke(width = 3.0f))
    } else {
        val hollowStroke = Stroke(width = 1.8f)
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
                drawRect(col, Offset(x - bodyW * 0.5f, top), Size(bodyW, bh), style = hollowStroke)
            } else {
                drawRect(col, Offset(x - bodyW * 0.5f, top), Size(bodyW, bh))
            }
        }
    }

    // 9. Parabolic SAR
    if (cfg.psar.enabled && bundle.psar.isNotEmpty()) {
        val psarR = (pxPerBar * 0.22f).coerceIn(2.5f, 5.5f)
        for (i in i0..min(i1, bundle.psar.lastIndex)) {
            val pt = bundle.psar[i] ?: continue
            drawCircle(
                color = if (pt.uptrend) palette.up else palette.down,
                radius = psarR,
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

    // 12. Armed Price Alerts Dashed Guide Lines (right-aligned label avoids colliding with top-left OHLC legend!)
    val alertLabelSizePx = 11.sp.toPx()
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
                pathEffect = ChartDrawCache.DASH_10_8,
            )
            val lbl = if (alert.name.isNotBlank()) "ALM · ${alert.name}" else "ALARM ${formatPrice(priceVal, decimals)}"
            drawCanvasLabel(
                cache = cache,
                text = lbl,
                x = plotW - 10f,
                y = (y - 7f).coerceIn(22f, plotH - 6f),
                textColor = Color(0xFFF59E0B),
                bgColor = palette.surface.copy(alpha = 0.88f),
                textSizePx = alertLabelSizePx,
                alignRight = true,
            )
        }
    }

    // 13. All Placed SQLite Drawings (All 15 Geometries + Touch Handles)
    for (d in drawings) {
        if (!d.visible || d.deleted) continue
        drawSingleDrawing(cache, d, proj, palette, decimals, selected = d.id == selectedDrawingId)
    }

    // 14. Active Drawing Placement Rubber-Band Preview
    if (draftPreview != null) {
        drawDraftPreview(cache, draftPreview, proj, palette, decimals)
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
                pathEffect = ChartDrawCache.DASH_8_6,
            )
        }
    }

    // 16. Precision Crosshair (Long-Press Scrub)
    if (crosshairIdx != null && crosshairPrice != null) {
        val cx = proj.idxToX(crosshairIdx.toDouble())
        val cy = proj.priceToY(crosshairPrice)
        drawLine(palette.textMuted.copy(alpha = 0.78f), Offset(cx, 0f), Offset(cx, plotH), 1.5f, pathEffect = ChartDrawCache.DASH_8_6)
        drawLine(palette.textMuted.copy(alpha = 0.78f), Offset(0f, cy), Offset(plotW, cy), 1.5f, pathEffect = ChartDrawCache.DASH_8_6)
        drawCircle(palette.accent, radius = 6f, center = Offset(cx, cy), style = Stroke(width = 2.4f))
    }
}
