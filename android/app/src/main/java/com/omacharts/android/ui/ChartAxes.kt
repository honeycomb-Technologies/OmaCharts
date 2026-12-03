package com.omacharts.android.ui

import android.graphics.Paint
import android.graphics.Typeface
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.CandleDto
import com.omacharts.android.data.DrawingDto
import com.omacharts.android.data.DynamicVrvpResult
import com.omacharts.android.data.MobileDrawingTool
import com.omacharts.android.data.formatBarTimestamp
import com.omacharts.android.data.formatCountdown
import com.omacharts.android.data.formatPrice
import com.omacharts.android.data.parseHexColor
import com.omacharts.android.data.remainingCandleCloseSec
import kotlinx.coroutines.delay
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.roundToInt

internal val Y_AXIS_WIDTH = 80.dp
internal val X_AXIS_HEIGHT = 32.dp

/** Price pill metadata for a visible Horizontal Line (`h-line`) or Horizontal Ray (`h-ray`) on the right Y-axis. */
internal data class HorizontalLineAxisTag(
    val id: String,
    val price: Double,
    val yPx: Float,
    val colorArgb: Long,
    val selected: Boolean,
)

/** Picks crisp dark or white foreground ink based on perceived RGB luminance of the pill color. */
internal fun contrastInkArgb(bgColorArgb: Long): Int {
    val r = ((bgColorArgb ushr 16) and 0xFFL) / 255f
    val g = ((bgColorArgb ushr 8) and 0xFFL) / 255f
    val b = (bgColorArgb and 0xFFL) / 255f
    val lum = 0.299f * r + 0.587f * g + 0.114f * b
    return if (lum > 0.56f) 0xFF0B0E14.toInt() else 0xFFFFFFFF.toInt()
}

/**
 * Extracts right Y-axis price tags for all visible Horizontal Lines (`h-line`) and Horizontal Rays
 * (`h-ray`, including an active draft preview), ordered so the selected/dragged line renders on top.
 */
internal fun extractHorizontalLineAxisTags(
    drawings: List<DrawingDto>,
    draftPreview: DrawingDraftPreview?,
    projection: ChartProjection,
    selectedDrawingId: String?,
): List<HorizontalLineAxisTag> {
    if (projection.plotH <= 1f) return emptyList()
    val out = ArrayList<HorizontalLineAxisTag>()

    for (d in drawings) {
        if (d.deleted || !d.visible) continue
        val g = d.geometry
        val kind = g["kind"]?.jsonPrimitive?.content ?: continue
        val price: Double = when (kind) {
            "h-line" -> g["price"]?.jsonPrimitive?.doubleOrNull ?: continue
            "h-ray" -> {
                val p1 = g["p1"] as? JsonObject ?: continue
                val t = p1["time"]?.jsonPrimitive?.longOrNull ?: continue
                if (projection.timeToX(t) > projection.plotW) continue
                p1["price"]?.jsonPrimitive?.doubleOrNull ?: continue
            }
            else -> continue
        }
        if (!price.isFinite()) continue
        val yPx = projection.priceToY(price)
        if (yPx < 0f || yPx > projection.plotH) continue
        out.add(
            HorizontalLineAxisTag(
                id = d.id,
                price = price,
                yPx = yPx,
                colorArgb = parseHexColor(d.color, 0xFFC084FC),
                selected = d.id == selectedDrawingId,
            ),
        )
    }

    if (draftPreview != null &&
        (draftPreview.tool == MobileDrawingTool.HLINE || draftPreview.tool == MobileDrawingTool.HRAY)
    ) {
        val pt = draftPreview.p2
        val reachesRight = draftPreview.tool == MobileDrawingTool.HLINE || projection.timeToX(pt.time) <= projection.plotW
        if (reachesRight && pt.price.isFinite()) {
            val yPx = projection.priceToY(pt.price)
            if (yPx in 0f..projection.plotH) {
                out.add(
                    HorizontalLineAxisTag(
                        id = "__draft__",
                        price = pt.price,
                        yPx = yPx,
                        colorArgb = 0xFFF59E0B,
                        selected = true,
                    ),
                )
            }
        }
    }

    // Unselected tags first, selected/draft tag last so active level always draws on top
    if (out.size > 1) {
        out.sortBy { if (it.selected) 1 else 0 }
    }
    return out
}

/**
 * Right Price Y-Axis: renders evenly spaced nice-number ticks directly on a single Canvas (zero
 * per-tick Compose node recomposition during 120Hz pan/fling!), plus clean floating badges for
 * Live Mark Price (+ isolated 1Hz countdown), VRVP POC, and Crosshair price.
 */
@Composable
internal fun ChartPriceYAxis(
    viewport: ChartViewportState,
    projection: ChartProjection?,
    priceTicks: List<PriceAxisTick>,
    activeCandles: List<CandleDto>,
    lastBar: CandleDto?,
    drawings: List<DrawingDto>,
    selectedDrawingId: String?,
    draftPreview: DrawingDraftPreview?,
    dynamicVrvp: DynamicVrvpResult?,
    showVrvpPoc: Boolean,
    showCountdown: Boolean,
    timeframe: String,
    crosshairPrice: Double?,
    plotSize: IntSize,
    decimals: Int,
    palette: OmaPalette,
    drawCache: ChartDrawCache,
    gestureActiveRef: BooleanArray,
) {
    val density = LocalDensity.current
    val haptic = LocalHapticFeedback.current
    val latestCandles by rememberUpdatedState(activeCandles)

    Box(
        modifier = Modifier
            .width(Y_AXIS_WIDTH)
            .fillMaxHeight()
            .clipToBounds()
            .background(palette.surface)
            .border(0.5.dp, palette.border)
            .pointerInput(Unit) {
                var lastAxisTapMs = 0L
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    gestureActiveRef[0] = true
                    val startY = down.position.y
                    val startBounds = viewport.resolvePriceBounds(latestCandles)
                    var dragged = false
                    try {
                        while (true) {
                            val ev = awaitPointerEvent()
                            val p = ev.changes.firstOrNull { it.pressed } ?: break
                            val dy = p.position.y - startY
                            if (!dragged && abs(dy) > 6f) dragged = true
                            if (dragged && startBounds != null) {
                                viewport.applyYAxisZoomFromBaseline(startBounds.first, startBounds.second, dy)
                                if (p.positionChanged()) p.consume()
                            }
                        }
                    } finally {
                        gestureActiveRef[0] = false
                    }
                    if (!dragged) {
                        val nowMs = System.currentTimeMillis()
                        if (nowMs - lastAxisTapMs < 320L) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            viewport.autoScale = true
                            lastAxisTapMs = 0L
                        } else {
                            lastAxisTapMs = nowMs
                        }
                    }
                }
            },
    ) {
        if (projection != null) {
            val pocHalfH = with(density) { 11.dp.roundToPx() }
            val crossHalfH = with(density) { 12.dp.roundToPx() }
            val avoidMarkPx = with(density) { (if (showCountdown) 28.dp else 20.dp).toPx() }
            val avoidPocPx = with(density) { 20.dp.toPx() }
            val avoidCrossPx = with(density) { 21.dp.toPx() }
            val avoidLinePx = with(density) { 15.dp.toPx() }
            val yLastCheck = lastBar?.let { projection.priceToY(it.close) }
            val yPocRaw = if (showVrvpPoc && dynamicVrvp != null) projection.priceToY(dynamicVrvp.pocPrice) else null
            val pocY = if (yPocRaw != null && (yLastCheck == null || abs(yPocRaw - yLastCheck) >= avoidMarkPx)) yPocRaw else null
            val yCrossCheck = crosshairPrice?.let { projection.priceToY(it) }
            val hLineTags = extractHorizontalLineAxisTags(drawings, draftPreview, projection, selectedDrawingId)

            // Draw nice-number ticks + horizontal line/ray price pills in one Canvas draw call (zero composable churn!)
            Canvas(modifier = Modifier.fillMaxSize()) {
                val paint = drawCache.axisTextPaint
                paint.textSize = 11.5.sp.toPx()
                paint.textAlign = Paint.Align.RIGHT
                val rightX = size.width - 5.dp.toPx()
                val fm = paint.fontMetrics
                val baselineShift = -(fm.ascent + fm.descent) * 0.5f
                val normalColor = palette.textMuted.toArgb()
                val majorColor = palette.text.copy(alpha = 0.90f).toArgb()

                for (tick in priceTicks) {
                    val yPx = tick.yPx
                    if (yLastCheck != null && abs(yPx - yLastCheck) < avoidMarkPx) continue
                    if (pocY != null && abs(yPx - pocY) < avoidPocPx) continue
                    if (yCrossCheck != null && abs(yPx - yCrossCheck) < avoidCrossPx) continue
                    if (hLineTags.any { abs(yPx - it.yPx) < avoidLinePx }) continue
                    paint.color = if (tick.isMajor) majorColor else normalColor
                    paint.typeface = if (tick.isMajor) ChartDrawCache.MONO_BOLD else Typeface.MONOSPACE
                    val clampedY = yPx.coerceIn(9.dp.toPx(), (size.height - 9.dp.toPx()).coerceAtLeast(9.dp.toPx()))
                    drawContext.canvas.nativeCanvas.drawText(
                        formatPrice(tick.price, decimals),
                        rightX,
                        clampedY + baselineShift,
                        paint,
                    )
                }

                if (hLineTags.isNotEmpty()) {
                    val pillH = 18.dp.toPx()
                    val halfH = pillH * 0.5f
                    val insetX = 2.dp.toPx()
                    val pillW = (size.width - insetX * 2f).coerceAtLeast(1f)
                    val corner = CornerRadius(3.dp.toPx(), 3.dp.toPx())
                    val textRightX = size.width - 6.dp.toPx()
                    paint.textSize = 10.5.sp.toPx()
                    paint.typeface = ChartDrawCache.MONO_BOLD
                    val tagFm = paint.fontMetrics
                    val tagBaselineShift = -(tagFm.ascent + tagFm.descent) * 0.5f
                    val maxTop = (size.height - pillH - 1f).coerceAtLeast(1f)

                    for (tag in hLineTags) {
                        val top = (tag.yPx - halfH).coerceIn(1f, maxTop)
                        drawRoundRect(
                            color = Color(tag.colorArgb),
                            topLeft = Offset(insetX, top),
                            size = Size(pillW, pillH),
                            cornerRadius = corner,
                        )
                        if (tag.selected) {
                            drawRoundRect(
                                color = Color.White.copy(alpha = 0.85f),
                                topLeft = Offset(insetX, top),
                                size = Size(pillW, pillH),
                                cornerRadius = corner,
                                style = Stroke(width = 1.dp.toPx()),
                            )
                        }
                        paint.color = contrastInkArgb(tag.colorArgb)
                        drawContext.canvas.nativeCanvas.drawText(
                            formatPrice(tag.price, decimals),
                            textRightX,
                            top + halfH + tagBaselineShift,
                            paint,
                        )
                    }
                }
            }

            if (pocY != null && dynamicVrvp != null) {
                val yPoc = pocY.roundToInt()
                if (yPoc in pocHalfH..(plotSize.height - pocHalfH)) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .offset { IntOffset(0, yPoc - pocHalfH) }
                            .padding(horizontal = 2.dp)
                            .clip(RoundedCornerShape(3.dp))
                            .background(Color(0xFF991B1B))
                            .padding(horizontal = 4.dp, vertical = 2.dp),
                    ) {
                        Text(
                            text = formatPrice(dynamicVrvp.pocPrice, decimals),
                            color = Color.White,
                            fontFamily = FontFamily.Monospace,
                            fontSize = 10.5.sp,
                            fontWeight = FontWeight.SemiBold,
                            textAlign = TextAlign.End,
                            maxLines = 1,
                            softWrap = false,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }

            if (crosshairPrice != null) {
                val yCross = projection.priceToY(crosshairPrice).roundToInt()
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .offset { IntOffset(0, (yCross - crossHalfH).coerceIn(2, max(2, plotSize.height - crossHalfH * 2 - 2))) }
                        .padding(horizontal = 2.dp)
                        .clip(RoundedCornerShape(3.dp))
                        .background(palette.surfaceAlt)
                        .border(0.75.dp, palette.accent, RoundedCornerShape(3.dp))
                        .padding(horizontal = 4.dp, vertical = 2.dp),
                ) {
                    Text(
                        text = formatPrice(crosshairPrice, decimals),
                        color = palette.text,
                        fontFamily = FontFamily.Monospace,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.SemiBold,
                        textAlign = TextAlign.End,
                        maxLines = 1,
                        softWrap = false,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }

            if (lastBar != null) {
                val up = lastBar.close >= lastBar.open
                val pillBg = if (up) palette.up else palette.down
                val pillH = with(density) { (if (showCountdown) 34.dp else 21.dp).roundToPx() }
                val yLast = projection.priceToY(lastBar.close).roundToInt()
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .offset {
                            IntOffset(0, (yLast - pillH / 2).coerceIn(2, max(2, plotSize.height - pillH - 2)))
                        }
                        .padding(horizontal = 2.dp)
                        .clip(RoundedCornerShape(3.dp))
                        .background(pillBg)
                        .padding(horizontal = 4.dp, vertical = 2.dp),
                    horizontalAlignment = Alignment.End,
                ) {
                    Text(
                        text = formatPrice(lastBar.close, decimals),
                        color = Color.White,
                        fontFamily = FontFamily.Monospace,
                        fontWeight = FontWeight.Bold,
                        fontSize = 11.5.sp,
                        lineHeight = 13.5.sp,
                        maxLines = 1,
                        softWrap = false,
                    )
                    if (showCountdown) {
                        LiveCountdownText(timeframe = timeframe)
                    }
                }
            }
        }
    }
}

/**
 * Bottom Time X-Axis: renders aligned clock/day ticks on a single Canvas (zero per-tick Compose
 * recomposition during 120Hz pan/fling!), plus crosshair timestamp badge & A/L/Fit corner controls.
 */
@Composable
internal fun ChartTimeXAxisRow(
    viewport: ChartViewportState,
    projection: ChartProjection?,
    timeTicks: List<TimeAxisTick>,
    activeCandles: List<CandleDto>,
    crosshairIdx: Int?,
    plotSize: IntSize,
    palette: OmaPalette,
    drawCache: ChartDrawCache,
    gestureActiveRef: BooleanArray,
    onCancelFling: () -> Unit,
    onCheckBackfill: (Int) -> Unit,
) {
    val density = LocalDensity.current
    val haptic = LocalHapticFeedback.current
    val latestCandles by rememberUpdatedState(activeCandles)
    val latestBackfillCheck by rememberUpdatedState(onCheckBackfill)

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(X_AXIS_HEIGHT)
            .background(palette.surface),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxHeight()
                .pointerInput(Unit) {
                    var lastAxisTapMs = 0L
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        onCancelFling()
                        gestureActiveRef[0] = true
                        val startX = down.position.x
                        var startVisStart = viewport.visStart
                        val startVisCount = viewport.visCount
                        var axisFirstBarTime = latestCandles.firstOrNull()?.time ?: 0L
                        var dragged = false
                        try {
                            while (true) {
                                val ev = awaitPointerEvent()
                                val p = ev.changes.firstOrNull { it.pressed } ?: break
                                val dx = p.position.x - startX
                                if (!dragged && abs(dx) > 6f) dragged = true
                                val liveCandles = latestCandles
                                if (dragged && liveCandles.isNotEmpty()) {
                                    val curFirstT = liveCandles.first().time
                                    if (curFirstT != axisFirstBarTime && axisFirstBarTime > 0L) {
                                        val shift = liveCandles.indexOfFirst { it.time >= axisFirstBarTime }.coerceAtLeast(0)
                                        startVisStart += shift.toDouble()
                                        axisFirstBarTime = curFirstT
                                    }
                                    viewport.applyXAxisScale(startVisStart, startVisCount, dx, liveCandles.size)
                                    latestBackfillCheck(liveCandles.size)
                                    if (p.positionChanged()) p.consume()
                                }
                            }
                        } finally {
                            gestureActiveRef[0] = false
                        }
                        if (!dragged) {
                            val nowMs = System.currentTimeMillis()
                            if (nowMs - lastAxisTapMs < 320L) {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                viewport.fitToLatest(latestCandles.size)
                                lastAxisTapMs = 0L
                            } else {
                                lastAxisTapMs = nowMs
                            }
                        }
                    }
                },
        ) {
            if (projection != null) {
                Canvas(modifier = Modifier.fillMaxSize()) {
                    val paint = drawCache.timeTextPaint
                    paint.textSize = 11.5.sp.toPx()
                    paint.textAlign = Paint.Align.CENTER
                    val fm = paint.fontMetrics
                    val baselineY = size.height * 0.5f - (fm.ascent + fm.descent) * 0.5f
                    val normalColor = palette.textMuted.toArgb()
                    val majorColor = palette.text.copy(alpha = 0.90f).toArgb()
                    val halfPad = 24.dp.toPx()

                    for (tick in timeTicks) {
                        paint.color = if (tick.isMajor) majorColor else normalColor
                        paint.typeface = if (tick.isMajor) ChartDrawCache.MONO_BOLD else Typeface.MONOSPACE
                        val clampedX = tick.xPx.coerceIn(halfPad, (size.width - halfPad).coerceAtLeast(halfPad))
                        drawContext.canvas.nativeCanvas.drawText(tick.label, clampedX, baselineY, paint)
                    }
                }

                if (crosshairIdx != null && crosshairIdx in activeCandles.indices) {
                    val cx = projection.idxToX(crosshairIdx.toDouble()).roundToInt()
                    val badgeW = with(density) { 108.dp.roundToPx() }
                    Box(
                        modifier = Modifier
                            .align(Alignment.CenterStart)
                            .offset { IntOffset((cx - badgeW / 2).coerceIn(2, max(2, plotSize.width - badgeW - 2)), 0) }
                            .clip(RoundedCornerShape(4.dp))
                            .background(palette.accent)
                            .padding(horizontal = 6.dp, vertical = 3.dp),
                    ) {
                        Text(
                            text = formatBarTimestamp(activeCandles[crosshairIdx].time),
                            color = if (palette.isLight) Color.White else palette.bg,
                            fontFamily = FontFamily.Monospace,
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 11.sp,
                            maxLines = 1,
                        )
                    }
                }
            }
        }

        Row(
            modifier = Modifier
                .width(Y_AXIS_WIDTH)
                .fillMaxHeight()
                .border(0.5.dp, palette.border)
                .padding(horizontal = 3.dp),
            horizontalArrangement = Arrangement.SpaceEvenly,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            AxisCornerButton("A", viewport.autoScale, palette) { viewport.autoScale = !viewport.autoScale }
            AxisCornerButton("L", viewport.logScale, palette) { viewport.logScale = !viewport.logScale }
            AxisCornerButton("Fit", false, palette) { viewport.fitToLatest(activeCandles.size) }
        }
    }
}

@Composable
private fun AxisCornerButton(label: String, active: Boolean, palette: OmaPalette, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(4.dp))
            .background(if (active) palette.accentSoft else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 5.dp, vertical = 5.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = if (active) palette.accent else palette.textMuted,
            fontFamily = FontFamily.Monospace,
            fontWeight = FontWeight.SemiBold,
            fontSize = 10.5.sp,
            maxLines = 1,
        )
    }
}

/** Isolated 1-second candle-close countdown ticker so ticking never recomposes the whole chart screen. */
@Composable
internal fun LiveCountdownText(timeframe: String) {
    var nowSec by remember { mutableLongStateOf(System.currentTimeMillis() / 1000L) }
    LaunchedEffect(Unit) {
        while (true) {
            nowSec = System.currentTimeMillis() / 1000L
            delay(1000L)
        }
    }
    Text(
        text = formatCountdown(remainingCandleCloseSec(nowSec, timeframe)),
        color = Color.White.copy(alpha = 0.92f),
        fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.Medium,
        fontSize = 10.5.sp,
        lineHeight = 12.5.sp,
        maxLines = 1,
        softWrap = false,
    )
}
