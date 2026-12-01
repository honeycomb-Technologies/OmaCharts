package com.omacharts.android.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp
import com.omacharts.android.data.MagnetMode
import com.omacharts.android.data.MobileDrawingTool

enum class DrawingToolGroup(val label: String, val tools: List<MobileDrawingTool>) {
    CURSOR("Cursor", listOf(MobileDrawingTool.CURSOR)),
    LINES(
        "Trend Lines",
        listOf(
            MobileDrawingTool.TRENDLINE,
            MobileDrawingTool.RAY,
            MobileDrawingTool.EXTENDED,
            MobileDrawingTool.HLINE,
            MobileDrawingTool.HRAY,
            MobileDrawingTool.VLINE,
            MobileDrawingTool.CHANNEL,
        ),
    ),
    FIB_RISK(
        "Fib & Positions",
        listOf(
            MobileDrawingTool.FIB,
            MobileDrawingTool.LONG_POS,
            MobileDrawingTool.SHORT_POS,
        ),
    ),
    SHAPES(
        "Shapes & Brush",
        listOf(
            MobileDrawingTool.RECT,
            MobileDrawingTool.BRUSH,
        ),
    ),
    TEXT("Text Note", listOf(MobileDrawingTool.TEXT)),
    MEASURE("Measure", listOf(MobileDrawingTool.MEASURE));

    val hasFlyout: Boolean get() = tools.size > 1
}

/** Crisp vector TradingView-authentic icon for every drawing tool (sharp at any DPI). */
@Composable
fun DrawingToolVectorIcon(
    tool: MobileDrawingTool,
    tint: Color,
    modifier: Modifier = Modifier.size(24.dp),
) {
    Canvas(modifier = modifier) {
        val w = size.width
        val h = size.height
        val sw = (w * 0.082f).coerceAtLeast(1.7f)
        val dash = PathEffect.dashPathEffect(floatArrayOf(w * 0.14f, w * 0.12f), 0f)
        when (tool) {
            MobileDrawingTool.CURSOR -> {
                drawLine(tint, Offset(w * 0.5f, h * 0.10f), Offset(w * 0.5f, h * 0.90f), sw, pathEffect = dash)
                drawLine(tint, Offset(w * 0.10f, h * 0.5f), Offset(w * 0.90f, h * 0.5f), sw, pathEffect = dash)
                drawCircle(tint, w * 0.09f, Offset(w * 0.5f, h * 0.5f))
            }
            MobileDrawingTool.TRENDLINE -> {
                drawLine(tint, Offset(w * 0.18f, h * 0.82f), Offset(w * 0.82f, h * 0.18f), sw, cap = StrokeCap.Round)
                drawCircle(tint, w * 0.105f, Offset(w * 0.18f, h * 0.82f))
                drawCircle(tint, w * 0.105f, Offset(w * 0.82f, h * 0.18f))
            }
            MobileDrawingTool.RAY -> {
                drawLine(tint, Offset(w * 0.18f, h * 0.80f), Offset(w * 0.86f, h * 0.16f), sw, cap = StrokeCap.Round)
                drawCircle(tint, w * 0.105f, Offset(w * 0.18f, h * 0.80f))
                drawCircle(tint, w * 0.095f, Offset(w * 0.52f, h * 0.48f))
            }
            MobileDrawingTool.EXTENDED -> {
                drawLine(tint, Offset(w * 0.08f, h * 0.90f), Offset(w * 0.92f, h * 0.10f), sw, cap = StrokeCap.Round)
                drawCircle(tint, w * 0.095f, Offset(w * 0.34f, h * 0.65f))
                drawCircle(tint, w * 0.095f, Offset(w * 0.66f, h * 0.35f))
            }
            MobileDrawingTool.HLINE -> {
                drawLine(tint, Offset(w * 0.08f, h * 0.5f), Offset(w * 0.92f, h * 0.5f), sw, cap = StrokeCap.Round)
                drawCircle(tint, w * 0.105f, Offset(w * 0.5f, h * 0.5f))
            }
            MobileDrawingTool.HRAY -> {
                drawLine(tint, Offset(w * 0.22f, h * 0.5f), Offset(w * 0.92f, h * 0.5f), sw, cap = StrokeCap.Round)
                drawCircle(tint, w * 0.105f, Offset(w * 0.22f, h * 0.5f))
            }
            MobileDrawingTool.VLINE -> {
                drawLine(tint, Offset(w * 0.5f, h * 0.08f), Offset(w * 0.5f, h * 0.92f), sw, cap = StrokeCap.Round)
                drawCircle(tint, w * 0.105f, Offset(w * 0.5f, h * 0.5f))
            }
            MobileDrawingTool.CHANNEL -> {
                drawLine(tint, Offset(w * 0.12f, h * 0.62f), Offset(w * 0.78f, h * 0.16f), sw, cap = StrokeCap.Round)
                drawLine(tint, Offset(w * 0.22f, h * 0.86f), Offset(w * 0.88f, h * 0.40f), sw, cap = StrokeCap.Round)
                drawLine(tint.copy(alpha = 0.45f), Offset(w * 0.17f, h * 0.74f), Offset(w * 0.83f, h * 0.28f), sw * 0.7f, pathEffect = dash)
            }
            MobileDrawingTool.FIB -> {
                for (f in listOf(0.18f, 0.40f, 0.62f, 0.84f)) {
                    drawLine(tint, Offset(w * 0.12f, h * f), Offset(w * 0.88f, h * f), sw * 0.85f, cap = StrokeCap.Round)
                }
            }
            MobileDrawingTool.RECT -> {
                drawRect(tint.copy(alpha = 0.16f), Offset(w * 0.16f, h * 0.24f), Size(w * 0.68f, h * 0.52f))
                drawRect(tint, Offset(w * 0.16f, h * 0.24f), Size(w * 0.68f, h * 0.52f), style = Stroke(sw))
            }
            MobileDrawingTool.LONG_POS -> {
                drawRect(Color(0xFF26A69A).copy(alpha = 0.45f), Offset(w * 0.16f, h * 0.16f), Size(w * 0.68f, h * 0.38f))
                drawRect(Color(0xFFEF5350).copy(alpha = 0.45f), Offset(w * 0.16f, h * 0.54f), Size(w * 0.68f, h * 0.30f))
                drawLine(tint, Offset(w * 0.14f, h * 0.54f), Offset(w * 0.86f, h * 0.54f), sw)
            }
            MobileDrawingTool.SHORT_POS -> {
                drawRect(Color(0xFFEF5350).copy(alpha = 0.45f), Offset(w * 0.16f, h * 0.16f), Size(w * 0.68f, h * 0.30f))
                drawRect(Color(0xFF26A69A).copy(alpha = 0.45f), Offset(w * 0.16f, h * 0.46f), Size(w * 0.68f, h * 0.38f))
                drawLine(tint, Offset(w * 0.14f, h * 0.46f), Offset(w * 0.86f, h * 0.46f), sw)
            }
            MobileDrawingTool.MEASURE -> {
                drawRect(tint.copy(alpha = 0.16f), Offset(w * 0.18f, h * 0.18f), Size(w * 0.64f, h * 0.64f))
                drawRect(tint, Offset(w * 0.18f, h * 0.18f), Size(w * 0.64f, h * 0.64f), style = Stroke(sw))
                drawLine(tint, Offset(w * 0.28f, h * 0.72f), Offset(w * 0.72f, h * 0.28f), sw, cap = StrokeCap.Round)
            }
            MobileDrawingTool.BRUSH -> {
                val p = Path().apply {
                    moveTo(w * 0.14f, h * 0.76f)
                    cubicTo(w * 0.35f, h * 0.20f, w * 0.55f, h * 0.85f, w * 0.86f, h * 0.24f)
                }
                drawPath(p, tint, style = Stroke(sw * 1.1f, cap = StrokeCap.Round))
            }
            MobileDrawingTool.TEXT -> {
                drawLine(tint, Offset(w * 0.20f, h * 0.22f), Offset(w * 0.80f, h * 0.22f), sw * 1.15f, cap = StrokeCap.Round)
                drawLine(tint, Offset(w * 0.50f, h * 0.22f), Offset(w * 0.50f, h * 0.82f), sw * 1.15f, cap = StrokeCap.Round)
                drawLine(tint, Offset(w * 0.36f, h * 0.82f), Offset(w * 0.64f, h * 0.82f), sw, cap = StrokeCap.Round)
            }
        }
    }
}

/** Crisp vector horseshoe Magnet icon. */
@Composable
fun MagnetVectorIcon(
    mode: MagnetMode,
    tint: Color,
    modifier: Modifier = Modifier.size(23.dp),
) {
    Canvas(modifier = modifier) {
        val w = size.width
        val h = size.height
        val sw = (w * 0.105f).coerceAtLeast(1.8f)
        val path = Path().apply {
            moveTo(w * 0.24f, h * 0.20f)
            lineTo(w * 0.24f, h * 0.56f)
            cubicTo(w * 0.24f, h * 0.88f, w * 0.76f, h * 0.88f, w * 0.76f, h * 0.56f)
            lineTo(w * 0.76f, h * 0.20f)
        }
        drawPath(path, tint, style = Stroke(sw, cap = StrokeCap.Round))
        drawLine(tint, Offset(w * 0.18f, h * 0.30f), Offset(w * 0.30f, h * 0.30f), sw * 0.85f)
        drawLine(tint, Offset(w * 0.70f, h * 0.30f), Offset(w * 0.82f, h * 0.30f), sw * 0.85f)
        if (mode == MagnetMode.STRONG) {
            drawCircle(tint, w * 0.08f, Offset(w * 0.50f, h * 0.24f))
        }
    }
}
