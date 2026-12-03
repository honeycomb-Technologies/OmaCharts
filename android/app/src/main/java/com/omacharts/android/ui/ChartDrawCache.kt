package com.omacharts.android.ui

import android.graphics.Paint
import android.graphics.Typeface
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.unit.sp

/**
 * Reusable Skia drawing scratch buffers (`Path`, `Paint`, and singleton `PathEffect`s)
 * remembered per chart canvas to guarantee zero per-frame native allocations at 60/120fps.
 */
class ChartDrawCache {
    val primaryPath = Path()
    val secondaryPath = Path()
    val labelPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.MONOSPACE
    }
    val axisTextPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.MONOSPACE
        textAlign = Paint.Align.RIGHT
    }
    val timeTextPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.MONOSPACE
        textAlign = Paint.Align.CENTER
    }

    companion object {
        val MONO_BOLD: Typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
        val DASH_6_6: PathEffect = PathEffect.dashPathEffect(floatArrayOf(6f, 6f), 0f)
        val DASH_8_6: PathEffect = PathEffect.dashPathEffect(floatArrayOf(8f, 6f), 0f)
        val DASH_10_8: PathEffect = PathEffect.dashPathEffect(floatArrayOf(10f, 8f), 0f)
        val DASH_14_9: PathEffect = PathEffect.dashPathEffect(floatArrayOf(14f, 9f), 0f)
        val DOT_4_6: PathEffect = PathEffect.dashPathEffect(floatArrayOf(4f, 6f), 0f)

        fun linePathEffect(style: String): PathEffect? = when (style) {
            "dashed" -> DASH_14_9
            "dotted" -> DOT_4_6
            else -> null
        }
    }
}

fun DrawScope.drawCanvasLabel(
    cache: ChartDrawCache,
    text: String,
    x: Float,
    y: Float,
    textColor: Color,
    bgColor: Color? = null,
    textSizePx: Float = 11.5.sp.toPx(),
    alignRight: Boolean = false,
) {
    val paint = cache.labelPaint
    paint.color = textColor.toArgb()
    paint.textSize = textSizePx
    val w = paint.measureText(text)
    val fm = paint.fontMetrics
    val h = fm.descent - fm.ascent
    val drawX = if (alignRight) x - w else x
    if (bgColor != null) {
        val padH = textSizePx * 0.28f
        val padV = textSizePx * 0.18f
        drawRect(
            color = bgColor,
            topLeft = Offset(drawX - padH, y - h + fm.descent - padV),
            size = Size(w + padH * 2f, h + padV * 2f),
        )
    }
    drawContext.canvas.nativeCanvas.drawText(text, drawX, y, paint)
}
