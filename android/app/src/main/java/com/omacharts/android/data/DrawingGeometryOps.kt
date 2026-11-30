package com.omacharts.android.data

import androidx.compose.ui.geometry.Offset
import com.omacharts.android.ui.ChartProjection
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

data class ChartPt(val time: Long, val price: Double)

enum class HandleKind {
    P1, P2, P3, TARGET, STOP, END_EDGE
}

data class DrawingHandlePos(
    val kind: HandleKind,
    val screen: Offset,
)

data class DrawingHit(
    val drawingId: String,
    val handle: HandleKind?,
)

val DEFAULT_FIB_RATIOS = listOf(
    0.0 to "#94A3B8",
    0.236 to "#F87171",
    0.382 to "#FB923C",
    0.5 to "#34D399",
    0.618 to "#FACC15",
    0.65 to "#EAB308",
    0.786 to "#38BDF8",
    1.0 to "#94A3B8",
    1.618 to "#C084FC",
)

val DRAWING_PALETTE_HEX = listOf(
    "#C084FC", // Lavender
    "#26A69A", // Bull Teal
    "#EF5350", // Bear Red
    "#FACC15", // Gold
    "#F59E0B", // Amber
    "#FFFFFF", // White
    "#EC4899", // Rose
    "#94A3B8", // Neutral Silver
)

private fun ptJson(pt: ChartPt): JsonObject = buildJsonObject {
    put("time", pt.time)
    put("price", pt.price)
}

fun JsonObject.readPt(key: String): ChartPt? {
    val o = this[key]?.jsonObject ?: return null
    val t = o["time"]?.jsonPrimitive?.longOrNull ?: return null
    val p = o["price"]?.jsonPrimitive?.doubleOrNull ?: return null
    return ChartPt(t, p)
}

/** OHLC Magnet Snap matching TradingView Weak/Strong magnet modes. */
fun applyMagnetSnap(
    rawX: Float,
    rawY: Float,
    proj: ChartProjection,
    mode: MagnetMode,
    weakRadiusPx: Float,
): ChartPt {
    val rawTime = proj.xToTime(rawX)
    val rawPrice = proj.yToPrice(rawY)
    if (mode == MagnetMode.OFF || proj.candles.isEmpty()) {
        return ChartPt(rawTime, rawPrice)
    }
    val idx = proj.xToIdx(rawX).roundToInt().coerceIn(0, proj.candles.lastIndex)
    val c = proj.candles[idx]
    val cX = proj.idxToX(idx.toDouble())
    if (mode == MagnetMode.WEAK && abs(rawX - cX) > weakRadiusPx * 1.4f) {
        return ChartPt(rawTime, rawPrice)
    }
    val candidates = listOf(c.open, c.high, c.low, c.close)
    var bestPrice = rawPrice
    var bestDist = Float.POSITIVE_INFINITY
    for (p in candidates) {
        val d = abs(proj.priceToY(p) - rawY)
        if (d < bestDist) {
            bestDist = d
            bestPrice = p
        }
    }
    val snap = mode == MagnetMode.STRONG || bestDist <= weakRadiusPx
    return if (snap) ChartPt(c.time, bestPrice) else ChartPt(rawTime, rawPrice)
}

/** Constructs any of the 15 Desktop-compatible `DrawingDto` objects ready for SQLite sync. */
fun createDrawing(
    tool: MobileDrawingTool,
    marketKey: String,
    p1: ChartPt,
    p2: ChartPt = p1,
    p3: ChartPt = p2,
    brushPoints: List<ChartPt> = emptyList(),
    textNote: String = "Note",
    color: String = "#C084FC",
    stepSec: Long = 900L,
): DrawingDto {
    val now = System.currentTimeMillis() / 1000L
    val id = "mob-${tool.kind}-${System.nanoTime()}"
    val geom: JsonObject = when (tool) {
        MobileDrawingTool.HLINE -> buildJsonObject {
            put("kind", "h-line")
            put("price", p1.price)
        }
        MobileDrawingTool.HRAY -> buildJsonObject {
            put("kind", "h-ray")
            put("p1", ptJson(p1))
        }
        MobileDrawingTool.VLINE -> buildJsonObject {
            put("kind", "v-line")
            put("time", p1.time)
        }
        MobileDrawingTool.TRENDLINE -> buildJsonObject {
            put("kind", "trendline")
            put("p1", ptJson(p1))
            put("p2", ptJson(p2))
            put("extend_left", false)
            put("extend_right", false)
        }
        MobileDrawingTool.RAY -> buildJsonObject {
            put("kind", "ray")
            put("p1", ptJson(p1))
            put("p2", ptJson(p2))
        }
        MobileDrawingTool.EXTENDED -> buildJsonObject {
            put("kind", "extended")
            put("p1", ptJson(p1))
            put("p2", ptJson(p2))
        }
        MobileDrawingTool.CHANNEL -> buildJsonObject {
            put("kind", "channel")
            put("p1", ptJson(p1))
            put("p2", ptJson(p2))
            put("p3", ptJson(p3))
            put("fill_opacity", 0.14)
        }
        MobileDrawingTool.FIB -> buildJsonObject {
            put("kind", "fib")
            put("p1", ptJson(p1))
            put("p2", ptJson(p2))
            put("extend_right", false)
            put("fill_opacity", 0.10)
            put(
                "levels",
                buildJsonArray {
                    for ((ratio, col) in DEFAULT_FIB_RATIOS) {
                        add(
                            buildJsonObject {
                                put("ratio", ratio)
                                put("color", col)
                                put("enabled", true)
                            },
                        )
                    }
                },
            )
        }
        MobileDrawingTool.RECT -> buildJsonObject {
            put("kind", "rect")
            put("p1", ptJson(p1))
            put("p2", ptJson(p2))
            put("fill_opacity", 0.16)
            put("show_midline", true)
        }
        MobileDrawingTool.LONG_POS -> {
            val risk = abs(p1.price - p2.price).coerceAtLeast(abs(p1.price) * 0.015)
            val target = max(p1.price + risk * 2.0, max(p1.price, p2.price))
            val stop = min(p1.price - risk, min(p1.price, p2.price)).coerceAtLeast(0.0)
            val endT = max(p2.time, p1.time + stepSec * 14L)
            buildJsonObject {
                put("kind", "long-pos")
                put("entry", ptJson(p1))
                put("stop_price", stop)
                put("target_price", target)
                put("end_time", endT)
                put("leverage", 5.0)
            }
        }
        MobileDrawingTool.SHORT_POS -> {
            val risk = abs(p1.price - p2.price).coerceAtLeast(abs(p1.price) * 0.015)
            val stop = max(p1.price + risk, max(p1.price, p2.price))
            val target = min(p1.price - risk * 2.0, min(p1.price, p2.price)).coerceAtLeast(0.0)
            val endT = max(p2.time, p1.time + stepSec * 14L)
            buildJsonObject {
                put("kind", "short-pos")
                put("entry", ptJson(p1))
                put("stop_price", stop)
                put("target_price", target)
                put("end_time", endT)
                put("leverage", 5.0)
            }
        }
        MobileDrawingTool.MEASURE -> buildJsonObject {
            put("kind", "measure")
            put("p1", ptJson(p1))
            put("p2", ptJson(p2))
        }
        MobileDrawingTool.BRUSH -> buildJsonObject {
            put("kind", "brush")
            put(
                "points",
                buildJsonArray {
                    for (bp in brushPoints) add(ptJson(bp))
                },
            )
        }
        MobileDrawingTool.TEXT -> buildJsonObject {
            put("kind", "text")
            put("point", ptJson(p1))
            put("text", textNote.ifBlank { "Note" })
            put("font_size", 13.0)
        }
        MobileDrawingTool.CURSOR -> buildJsonObject {
            put("kind", "h-line")
            put("price", p1.price)
        }
    }
    return DrawingDto(
        id = id,
        marketKey = marketKey,
        color = color,
        lineWidth = 2.0f,
        lineStyle = "solid",
        locked = false,
        visible = true,
        label = null,
        geometry = geom,
        updatedAt = now,
        deleted = false,
    )
}

/** Extracts editable control handle positions in screen coordinates for any drawing. */
fun extractDrawingHandles(drawing: DrawingDto, proj: ChartProjection): List<DrawingHandlePos> {
    val g = drawing.geometry
    val kind = g["kind"]?.jsonPrimitive?.content ?: return emptyList()
    return when (kind) {
        "h-line" -> {
            val p = g["price"]?.jsonPrimitive?.doubleOrNull ?: return emptyList()
            listOf(DrawingHandlePos(HandleKind.P1, Offset(proj.plotW * 0.5f, proj.priceToY(p))))
        }
        "h-ray" -> {
            val p1 = g.readPt("p1") ?: return emptyList()
            listOf(DrawingHandlePos(HandleKind.P1, Offset(proj.timeToX(p1.time), proj.priceToY(p1.price))))
        }
        "v-line" -> {
            val t = g["time"]?.jsonPrimitive?.longOrNull ?: return emptyList()
            listOf(DrawingHandlePos(HandleKind.P1, Offset(proj.timeToX(t), proj.plotH * 0.5f)))
        }
        "trendline", "ray", "extended", "fib", "rect", "measure" -> {
            val p1 = g.readPt("p1") ?: return emptyList()
            val p2 = g.readPt("p2") ?: return emptyList()
            listOf(
                DrawingHandlePos(HandleKind.P1, Offset(proj.timeToX(p1.time), proj.priceToY(p1.price))),
                DrawingHandlePos(HandleKind.P2, Offset(proj.timeToX(p2.time), proj.priceToY(p2.price))),
            )
        }
        "channel" -> {
            val p1 = g.readPt("p1") ?: return emptyList()
            val p2 = g.readPt("p2") ?: return emptyList()
            val p3 = g.readPt("p3") ?: return emptyList()
            listOf(
                DrawingHandlePos(HandleKind.P1, Offset(proj.timeToX(p1.time), proj.priceToY(p1.price))),
                DrawingHandlePos(HandleKind.P2, Offset(proj.timeToX(p2.time), proj.priceToY(p2.price))),
                DrawingHandlePos(HandleKind.P3, Offset(proj.timeToX(p3.time), proj.priceToY(p3.price))),
            )
        }
        "long-pos", "short-pos" -> {
            val entry = g.readPt("entry") ?: return emptyList()
            val stop = g["stop_price"]?.jsonPrimitive?.doubleOrNull ?: return emptyList()
            val target = g["target_price"]?.jsonPrimitive?.doubleOrNull ?: return emptyList()
            val endT = g["end_time"]?.jsonPrimitive?.longOrNull ?: (entry.time + proj.safeStepSec * 10L)
            val x1 = proj.timeToX(entry.time)
            val x2 = proj.timeToX(endT)
            val xMid = (x1 + x2) * 0.5f
            listOf(
                DrawingHandlePos(HandleKind.P1, Offset(x1, proj.priceToY(entry.price))),
                DrawingHandlePos(HandleKind.TARGET, Offset(xMid, proj.priceToY(target))),
                DrawingHandlePos(HandleKind.STOP, Offset(xMid, proj.priceToY(stop))),
                DrawingHandlePos(HandleKind.END_EDGE, Offset(x2, proj.priceToY(entry.price))),
            )
        }
        "text" -> {
            val pt = g.readPt("point") ?: return emptyList()
            listOf(DrawingHandlePos(HandleKind.P1, Offset(proj.timeToX(pt.time), proj.priceToY(pt.price))))
        }
        else -> emptyList()
    }
}

/** Updates a single handle of a drawing cleanly (mirroring Desktop `Drawing::set_handle`). */
fun updateDrawingHandle(drawing: DrawingDto, handle: HandleKind, pt: ChartPt): DrawingDto {
    if (drawing.locked) return drawing
    val g = drawing.geometry
    val kind = g["kind"]?.jsonPrimitive?.content ?: return drawing
    val nextMap = g.toMutableMap()
    when (kind) {
        "h-line" -> nextMap["price"] = JsonPrimitive(pt.price)
        "h-ray" -> nextMap["p1"] = ptJson(pt)
        "v-line" -> nextMap["time"] = JsonPrimitive(pt.time)
        "trendline", "ray", "extended", "fib", "rect", "measure" -> {
            if (handle == HandleKind.P1) nextMap["p1"] = ptJson(pt)
            else if (handle == HandleKind.P2) nextMap["p2"] = ptJson(pt)
        }
        "channel" -> {
            when (handle) {
                HandleKind.P1 -> nextMap["p1"] = ptJson(pt)
                HandleKind.P2 -> nextMap["p2"] = ptJson(pt)
                HandleKind.P3 -> nextMap["p3"] = ptJson(pt)
                else -> {}
            }
        }
        "long-pos", "short-pos" -> {
            val curEntry = g.readPt("entry") ?: pt
            val curEnd = g["end_time"]?.jsonPrimitive?.longOrNull ?: (curEntry.time + 3600L)
            when (handle) {
                HandleKind.P1 -> {
                    val span = (curEnd - curEntry.time).coerceAtLeast(60L)
                    nextMap["entry"] = ptJson(pt)
                    if (curEnd <= pt.time) nextMap["end_time"] = JsonPrimitive(pt.time + span)
                }
                HandleKind.TARGET -> nextMap["target_price"] = JsonPrimitive(pt.price.coerceAtLeast(0.0))
                HandleKind.STOP -> nextMap["stop_price"] = JsonPrimitive(pt.price.coerceAtLeast(0.0))
                HandleKind.END_EDGE -> nextMap["end_time"] = JsonPrimitive(max(curEntry.time + 60L, pt.time))
                else -> {}
            }
        }
        "text" -> nextMap["point"] = ptJson(pt)
    }
    return drawing.copy(geometry = JsonObject(nextMap), updatedAt = System.currentTimeMillis() / 1000L)
}

/** Translates an entire drawing by `(dt, dp)` cleanly when dragging its body. */
fun translateDrawing(drawing: DrawingDto, dt: Long, dp: Double): DrawingDto {
    if (drawing.locked) return drawing
    val g = drawing.geometry
    val kind = g["kind"]?.jsonPrimitive?.content ?: return drawing
    val nextMap = g.toMutableMap()
    fun shiftKey(key: String) {
        val cur = g.readPt(key) ?: return
        nextMap[key] = ptJson(ChartPt(cur.time + dt, cur.price + dp))
    }
    when (kind) {
        "h-line" -> {
            val p = g["price"]?.jsonPrimitive?.doubleOrNull ?: return drawing
            nextMap["price"] = JsonPrimitive(p + dp)
        }
        "h-ray" -> shiftKey("p1")
        "v-line" -> {
            val t = g["time"]?.jsonPrimitive?.longOrNull ?: return drawing
            nextMap["time"] = JsonPrimitive(t + dt)
        }
        "trendline", "ray", "extended", "fib", "rect", "measure" -> {
            shiftKey("p1")
            shiftKey("p2")
        }
        "channel" -> {
            shiftKey("p1")
            shiftKey("p2")
            shiftKey("p3")
        }
        "long-pos", "short-pos" -> {
            shiftKey("entry")
            g["stop_price"]?.jsonPrimitive?.doubleOrNull?.let { nextMap["stop_price"] = JsonPrimitive(it + dp) }
            g["target_price"]?.jsonPrimitive?.doubleOrNull?.let { nextMap["target_price"] = JsonPrimitive(it + dp) }
            g["end_time"]?.jsonPrimitive?.longOrNull?.let { nextMap["end_time"] = JsonPrimitive(it + dt) }
        }
        "text" -> shiftKey("point")
        "brush" -> {
            val arr = g["points"]?.jsonArray ?: return drawing
            nextMap["points"] = JsonArray(
                arr.mapNotNull { el ->
                    val o = el.jsonObject
                    val t = o["time"]?.jsonPrimitive?.longOrNull ?: return@mapNotNull null
                    val p = o["price"]?.jsonPrimitive?.doubleOrNull ?: return@mapNotNull null
                    ptJson(ChartPt(t + dt, p + dp))
                },
            )
        }
    }
    return drawing.copy(geometry = JsonObject(nextMap), updatedAt = System.currentTimeMillis() / 1000L)
}

/** Clips an infinite ray or extended line cleanly to the plot viewport using Liang-Barsky. */
fun clipRayToViewport(
    x1: Float,
    y1: Float,
    x2: Float,
    y2: Float,
    w: Float,
    h: Float,
    extendLeft: Boolean,
    extendRight: Boolean,
): Pair<Offset, Offset>? {
    val dx = x2 - x1
    val dy = y2 - y1
    if (hypot(dx, dy) < 1e-4f) return Offset(x1, y1) to Offset(x2, y2)
    var tMin = if (extendLeft) -1e6f else 0f
    var tMax = if (extendRight) 1e6f else 1f
    val edges = arrayOf(
        -dx to x1,
        dx to (w - x1),
        -dy to y1,
        dy to (h - y1),
    )
    for ((p, q) in edges) {
        if (abs(p) < 1e-6f) {
            if (q < 0f) return null
        } else {
            val t = q / p
            if (p < 0f) {
                if (t > tMax) return null
                if (t > tMin) tMin = t
            } else {
                if (t < tMin) return null
                if (t < tMax) tMax = t
            }
        }
    }
    return Offset(x1 + tMin * dx, y1 + tMin * dy) to Offset(x1 + tMax * dx, y1 + tMax * dy)
}

fun distToSegment(px: Float, py: Float, x1: Float, y1: Float, x2: Float, y2: Float): Float {
    val dx = x2 - x1
    val dy = y2 - y1
    val lenSq = dx * dx + dy * dy
    if (lenSq < 1e-6f) return hypot(px - x1, py - y1)
    val t = (((px - x1) * dx + (py - y1) * dy) / lenSq).coerceIn(0f, 1f)
    return hypot(px - (x1 + t * dx), py - (y1 + t * dy))
}

/** Generous finger-friendly hit test: checks handles of selected drawing FIRST, then all drawing bodies. */
fun hitTestDrawings(
    touch: Offset,
    drawings: List<DrawingDto>,
    selectedId: String?,
    proj: ChartProjection,
    handleRadiusPx: Float,
    bodyRadiusPx: Float,
): DrawingHit? {
    // 1. Prioritize grabbing handles of the currently selected drawing
    if (selectedId != null) {
        val sel = drawings.firstOrNull { it.id == selectedId && it.visible && !it.deleted && !it.locked }
        if (sel != null) {
            val handles = extractDrawingHandles(sel, proj)
            var bestH: HandleKind? = null
            var bestD = handleRadiusPx
            for (h in handles) {
                val d = hypot(touch.x - h.screen.x, touch.y - h.screen.y)
                if (d < bestD) {
                    bestD = d
                    bestH = h.kind
                }
            }
            if (bestH != null) return DrawingHit(sel.id, bestH)
        }
    }

    // 2. Check all visible drawings (top-most first)
    for (d in drawings.asReversed()) {
        if (!d.visible || d.deleted) continue
        val g = d.geometry
        val kind = g["kind"]?.jsonPrimitive?.content ?: continue
        val hit = when (kind) {
            "h-line" -> {
                val p = g["price"]?.jsonPrimitive?.doubleOrNull ?: continue
                abs(touch.y - proj.priceToY(p)) <= bodyRadiusPx
            }
            "h-ray" -> {
                val p1 = g.readPt("p1") ?: continue
                val x1 = proj.timeToX(p1.time)
                val y1 = proj.priceToY(p1.price)
                touch.x >= x1 - bodyRadiusPx && abs(touch.y - y1) <= bodyRadiusPx
            }
            "v-line" -> {
                val t = g["time"]?.jsonPrimitive?.longOrNull ?: continue
                abs(touch.x - proj.timeToX(t)) <= bodyRadiusPx
            }
            "trendline", "ray", "extended" -> {
                val p1 = g.readPt("p1") ?: continue
                val p2 = g.readPt("p2") ?: continue
                val clipped = clipRayToViewport(
                    proj.timeToX(p1.time),
                    proj.priceToY(p1.price),
                    proj.timeToX(p2.time),
                    proj.priceToY(p2.price),
                    proj.plotW,
                    proj.plotH,
                    extendLeft = kind == "extended",
                    extendRight = kind == "ray" || kind == "extended",
                ) ?: continue
                distToSegment(
                    touch.x, touch.y,
                    clipped.first.x, clipped.first.y,
                    clipped.second.x, clipped.second.y,
                ) <= bodyRadiusPx
            }
            "rect", "fib", "measure" -> {
                val p1 = g.readPt("p1") ?: continue
                val p2 = g.readPt("p2") ?: continue
                val x1 = proj.timeToX(p1.time)
                val y1 = proj.priceToY(p1.price)
                val x2 = proj.timeToX(p2.time)
                val y2 = proj.priceToY(p2.price)
                val minX = min(x1, x2) - bodyRadiusPx * 0.5f
                val maxX = max(x1, x2) + bodyRadiusPx * 0.5f
                val minY = min(y1, y2) - bodyRadiusPx * 0.5f
                val maxY = max(y1, y2) + bodyRadiusPx * 0.5f
                touch.x in minX..maxX && touch.y in minY..maxY
            }
            "channel" -> {
                val p1 = g.readPt("p1") ?: continue
                val p2 = g.readPt("p2") ?: continue
                val p3 = g.readPt("p3") ?: continue
                val x1 = proj.timeToX(p1.time); val y1 = proj.priceToY(p1.price)
                val x2 = proj.timeToX(p2.time); val y2 = proj.priceToY(p2.price)
                val x3 = proj.timeToX(p3.time); val y3 = proj.priceToY(p3.price)
                val dx = x3 - x1; val dy = y3 - y1
                distToSegment(touch.x, touch.y, x1, y1, x2, y2) <= bodyRadiusPx ||
                    distToSegment(touch.x, touch.y, x1 + dx, y1 + dy, x2 + dx, y2 + dy) <= bodyRadiusPx
            }
            "long-pos", "short-pos" -> {
                val entry = g.readPt("entry") ?: continue
                val stop = g["stop_price"]?.jsonPrimitive?.doubleOrNull ?: continue
                val target = g["target_price"]?.jsonPrimitive?.doubleOrNull ?: continue
                val endT = g["end_time"]?.jsonPrimitive?.longOrNull ?: (entry.time + proj.safeStepSec * 10L)
                val x1 = proj.timeToX(entry.time)
                val x2 = proj.timeToX(endT)
                val yTop = min(proj.priceToY(target), proj.priceToY(stop))
                val yBot = max(proj.priceToY(target), proj.priceToY(stop))
                touch.x in (min(x1, x2) - 12f)..(max(x1, x2) + 12f) &&
                    touch.y in (yTop - 12f)..(yBot + 12f)
            }
            "text" -> {
                val pt = g.readPt("point") ?: continue
                hypot(touch.x - proj.timeToX(pt.time), touch.y - proj.priceToY(pt.price)) <= bodyRadiusPx * 1.6f
            }
            "brush" -> {
                val arr = g["points"]?.jsonArray ?: continue
                var close = false
                for (i in 1 until arr.size) {
                    val o1 = arr[i - 1].jsonObject
                    val o2 = arr[i].jsonObject
                    val t1 = o1["time"]?.jsonPrimitive?.longOrNull ?: continue
                    val p1 = o1["price"]?.jsonPrimitive?.doubleOrNull ?: continue
                    val t2 = o2["time"]?.jsonPrimitive?.longOrNull ?: continue
                    val p2 = o2["price"]?.jsonPrimitive?.doubleOrNull ?: continue
                    if (distToSegment(
                            touch.x, touch.y,
                            proj.timeToX(t1), proj.priceToY(p1),
                            proj.timeToX(t2), proj.priceToY(p2),
                        ) <= bodyRadiusPx
                    ) {
                        close = true
                        break
                    }
                }
                close
            }
            else -> false
        }
        if (hit) return DrawingHit(d.id, null)
    }
    return null
}
