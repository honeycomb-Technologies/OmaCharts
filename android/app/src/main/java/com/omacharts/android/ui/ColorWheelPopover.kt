package com.omacharts.android.ui

import android.graphics.Color as AndroidColor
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
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.DRAWING_PALETTE_HEX
import com.omacharts.android.data.parseHexColor
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

fun hexToHsv(hex: String): FloatArray {
    val hsv = FloatArray(3)
    val argb = parseHexColor(hex).toInt()
    AndroidColor.colorToHSV(argb, hsv)
    return hsv
}

fun hsvToHex(hue: Float, sat: Float, value: Float): String {
    val h = ((hue % 360f) + 360f) % 360f
    val argb = AndroidColor.HSVToColor(floatArrayOf(h, sat.coerceIn(0f, 1f), value.coerceIn(0.05f, 1f)))
    return String.format("#%06X", argb and 0xFFFFFF)
}

/**
 * Interactive Touch HSV Polar Color Wheel + Brightness Slider + Quick Swatch Popover
 * matching OmaCharts Desktop & TradingView floating drawing toolbar UX.
 */
@Composable
fun ColorWheelPopover(
    currentHex: String,
    palette: OmaPalette,
    onColorChange: (String) -> Unit,
    onDone: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val init = remember { hexToHsv(currentHex) }
    var hue by remember { mutableFloatStateOf(init[0]) }
    var sat by remember { mutableFloatStateOf(init[1]) }
    var value by remember { mutableFloatStateOf(init[2].coerceAtLeast(0.15f)) }

    // Sync only when currentHex changes externally (e.g. switching drawings) without jittering polar drag
    LaunchedEffect(currentHex) {
        if (!currentHex.equals(hsvToHex(hue, sat, value), ignoreCase = true)) {
            val next = hexToHsv(currentHex)
            hue = next[0]
            sat = next[1]
            value = next[2].coerceAtLeast(0.15f)
        }
    }

    val pickedHex = hsvToHex(hue, sat, value)
    val pickedColor = Color(parseHexColor(pickedHex))

    val hueSpectrum = remember {
        listOf(
            Color(0xFFFF0000),
            Color(0xFFFFFF00),
            Color(0xFF00FF00),
            Color(0xFF00FFFF),
            Color(0xFF0000FF),
            Color(0xFFFF00FF),
            Color(0xFFFF0000),
        )
    }

    Column(
        modifier = modifier
            .width(252.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(palette.surface.copy(alpha = 0.98f))
            .border(0.75.dp, palette.border, RoundedCornerShape(12.dp))
            .pointerInput(Unit) {}
            .padding(12.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        // Touch-draggable Polar HSV Color Wheel
        Canvas(
            modifier = Modifier
                .size(172.dp)
                .semantics { contentDescription = "HSV color wheel" }
                .pointerInput(Unit) {
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        fun applyOffset(pos: Offset) {
                            val cx = size.width * 0.5f
                            val cy = size.height * 0.5f
                            val maxR = minOf(cx, cy) - 6f
                            val dx = pos.x - cx
                            val dy = pos.y - cy
                            val angle = ((atan2(dy, dx) * 180.0 / PI).toFloat() + 360f) % 360f
                            val newSat = (hypot(dx, dy) / maxR).coerceIn(0f, 1f)
                            hue = angle
                            sat = newSat
                            onColorChange(hsvToHex(hue, sat, value))
                        }
                        applyOffset(down.position)
                        down.consume()
                        while (true) {
                            val ev = awaitPointerEvent()
                            val p = ev.changes.firstOrNull { it.pressed } ?: break
                            applyOffset(p.position)
                            if (p.positionChanged()) p.consume()
                        }
                    }
                },
        ) {
            val cx = size.width * 0.5f
            val cy = size.height * 0.5f
            val r = minOf(cx, cy) - 6f
            val center = Offset(cx, cy)

            drawCircle(
                brush = Brush.sweepGradient(hueSpectrum, center = center),
                radius = r,
                center = center,
            )
            drawCircle(
                brush = Brush.radialGradient(
                    colors = listOf(Color.White, Color.White.copy(alpha = 0f)),
                    center = center,
                    radius = r,
                ),
                radius = r,
                center = center,
            )
            if (value < 0.99f) {
                drawCircle(
                    color = Color.Black.copy(alpha = (1f - value).coerceIn(0f, 0.92f)),
                    radius = r,
                    center = center,
                )
            }
            drawCircle(
                color = Color.White.copy(alpha = 0.22f),
                radius = r,
                center = center,
                style = Stroke(width = 1.5f),
            )

            // Crisp selection reticle
            val rad = hue * (PI.toFloat() / 180f)
            val hx = cx + cos(rad) * sat * r
            val hy = cy + sin(rad) * sat * r
            val handle = Offset(hx, hy)
            drawCircle(Color.Black.copy(alpha = 0.65f), radius = 12.dp.toPx(), center = handle)
            drawCircle(Color.White, radius = 9.5.dp.toPx(), center = handle)
            drawCircle(pickedColor, radius = 7.dp.toPx(), center = handle)
        }

        // Touch-draggable Brightness (Value) Slider (34dp tall touch zone)
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(34.dp)
                .semantics { contentDescription = "Brightness slider" }
                .pointerInput(Unit) {
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        fun applyX(x: Float) {
                            val newVal = (x / size.width.coerceAtLeast(1)).coerceIn(0.08f, 1f)
                            value = newVal
                            onColorChange(hsvToHex(hue, sat, value))
                        }
                        applyX(down.position.x)
                        down.consume()
                        while (true) {
                            val ev = awaitPointerEvent()
                            val p = ev.changes.firstOrNull { it.pressed } ?: break
                            applyX(p.position.x)
                            if (p.positionChanged()) p.consume()
                        }
                    }
                },
        ) {
            val barH = 14.dp.toPx()
            val y0 = (size.height - barH) * 0.5f
            val fullColor = Color(parseHexColor(hsvToHex(hue, sat, 1f)))
            drawRoundRect(
                brush = Brush.horizontalGradient(listOf(Color.Black, fullColor)),
                topLeft = Offset(0f, y0),
                size = Size(size.width, barH),
                cornerRadius = CornerRadius(barH * 0.5f, barH * 0.5f),
            )
            drawRoundRect(
                color = Color.White.copy(alpha = 0.22f),
                topLeft = Offset(0f, y0),
                size = Size(size.width, barH),
                cornerRadius = CornerRadius(barH * 0.5f, barH * 0.5f),
                style = Stroke(width = 1f),
            )
            val tx = (value * size.width).coerceIn(11.dp.toPx(), size.width - 11.dp.toPx())
            val ty = size.height * 0.5f
            drawCircle(Color.Black.copy(alpha = 0.65f), radius = 11.5.dp.toPx(), center = Offset(tx, ty))
            drawCircle(Color.White, radius = 9.dp.toPx(), center = Offset(tx, ty))
            drawCircle(pickedColor, radius = 6.5.dp.toPx(), center = Offset(tx, ty))
        }

        // Quick Preset Swatches (2 rows of 4 with 42dp touch targets)
        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            DRAWING_PALETTE_HEX.chunked(4).forEach { rowHexes ->
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceEvenly,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    rowHexes.forEach { hex ->
                        val selected = pickedHex.equals(hex, ignoreCase = true)
                        Box(
                            modifier = Modifier
                                .size(42.dp)
                                .clip(CircleShape)
                                .semantics { contentDescription = "Swatch $hex" }
                                .clickable {
                                    val next = hexToHsv(hex)
                                    hue = next[0]
                                    sat = next[1]
                                    value = next[2].coerceAtLeast(0.15f)
                                    onColorChange(hex)
                                },
                            contentAlignment = Alignment.Center,
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(24.dp)
                                    .clip(CircleShape)
                                    .background(Color(parseHexColor(hex)))
                                    .border(
                                        width = if (selected) 2.5.dp else 1.dp,
                                        color = if (selected) palette.text else palette.border,
                                        shape = CircleShape,
                                    ),
                            )
                        }
                    }
                }
            }
        }

        // Hex Readout + Done
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .size(18.dp)
                    .clip(RoundedCornerShape(4.dp))
                    .background(pickedColor)
                    .border(0.75.dp, palette.border, RoundedCornerShape(4.dp)),
            )
            Spacer(Modifier.width(8.dp))
            Text(
                text = pickedHex,
                color = palette.textMuted,
                fontFamily = FontFamily.Monospace,
                fontSize = 13.sp,
                fontWeight = FontWeight.Medium,
                modifier = Modifier.weight(1f),
            )
            Box(
                modifier = Modifier
                    .height(38.dp)
                    .clip(RoundedCornerShape(7.dp))
                    .background(palette.accentSoft)
                    .clickable(onClick = onDone)
                    .padding(horizontal = 16.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = "Done",
                    color = palette.accent,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.SemiBold,
                )
            }
        }
    }
}
