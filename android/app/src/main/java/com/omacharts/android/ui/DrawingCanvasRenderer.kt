package com.omacharts.android.ui

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.ChartPt
import com.omacharts.android.data.DrawingDto
import com.omacharts.android.data.HandleKind
import com.omacharts.android.data.MobileDrawingTool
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
import kotlin.math.max
import kotlin.math.min

data class DrawingDraftPreview(
    val tool: MobileDrawingTool,
    val p1: ChartPt,
    val p2: ChartPt,
    val p3: ChartPt? = null,
    val brushPoints: List<ChartPt> = emptyList(),
)

internal fun DrawScope.drawSingleDrawing(
    cache: ChartDrawCache,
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
    val fx = ChartDrawCache.linePathEffect(d.lineStyle)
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
            val fillPath = cache.primaryPath.apply {
                rewind()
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
                pathEffect = ChartDrawCache.DASH_8_6,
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
                pathEffect = ChartDrawCache.DASH_6_6,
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
            val lblPx = 11.sp.toPx()
            for ((ratio, lCol) in pairs) {
                val lvP = p2.price + spanP * ratio
                val y = proj.priceToY(lvP)
                if (y !in -20f..(plotH + 20f)) continue
                drawLine(lCol.copy(alpha = 0.85f), Offset(leftX, y), Offset(rightX, y), strokeWidth = 1.8f)
                drawCanvasLabel(
                    cache = cache,
                    text = "%.3f (%s)".format(ratio, formatPrice(lvP, decimals)),
                    x = leftX + 8f,
                    y = y - 6f,
                    textColor = lCol,
                    textSizePx = lblPx,
                )
            }
            drawLine(
                col.copy(alpha = 0.45f),
                Offset(x1, proj.priceToY(p1.price)),
                Offset(x2, proj.priceToY(p2.price)),
                strokeWidth = 1.4f,
                pathEffect = ChartDrawCache.DASH_6_6,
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
                cache = cache,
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
                cache = cache,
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
            val path = cache.primaryPath.apply { rewind() }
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
                cache = cache,
                text = txt,
                x = proj.timeToX(pt.time),
                y = proj.priceToY(pt.price),
                textColor = col,
                bgColor = palette.surface.copy(alpha = 0.88f),
                textSizePx = 13.sp.toPx(),
            )
        }
    }

    if (selected) {
        val handles = extractDrawingHandles(d, proj)
        val stroke = Stroke(width = 3.6f)
        for (h in handles) {
            val hCol = when (h.kind) {
                HandleKind.TARGET -> palette.up
                HandleKind.STOP -> palette.down
                else -> palette.accent
            }
            drawCircle(hCol.copy(alpha = 0.28f), radius = 22f, center = h.screen)
            drawCircle(palette.bg, radius = 11f, center = h.screen)
            drawCircle(hCol, radius = 11f, center = h.screen, style = stroke)
        }
    }
}

internal fun DrawScope.drawDraftPreview(
    cache: ChartDrawCache,
    draft: DrawingDraftPreview,
    proj: ChartProjection,
    palette: OmaPalette,
    decimals: Int,
) {
    val col = palette.accent
    val x1 = proj.timeToX(draft.p1.time); val y1 = proj.priceToY(draft.p1.price)
    val x2 = proj.timeToX(draft.p2.time); val y2 = proj.priceToY(draft.p2.price)
    val dash = ChartDrawCache.DASH_10_8
    when (draft.tool) {
        MobileDrawingTool.HLINE -> drawLine(col, Offset(0f, y2), Offset(size.width, y2), 2.5f, pathEffect = dash)
        MobileDrawingTool.HRAY -> drawLine(col, Offset(x2, y2), Offset(size.width, y2), 2.5f, pathEffect = dash)
        MobileDrawingTool.VLINE -> drawLine(col, Offset(x2, 0f), Offset(x2, size.height), 2.5f, pathEffect = dash)
        MobileDrawingTool.BRUSH -> {
            val pts = draft.brushPoints
            if (pts.size >= 2) {
                val p = cache.primaryPath.apply { rewind() }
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
                    cache = cache,
                    text = "${formatPrice(abs(dp), decimals)} (${formatSignedPct(pct)})",
                    x = tl.x + 10f,
                    y = (tl.y - 10f).coerceAtLeast(34f),
                    textColor = Color.White,
                    bgColor = col.copy(alpha = 0.92f),
                    textSizePx = 11.5.sp.toPx(),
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
