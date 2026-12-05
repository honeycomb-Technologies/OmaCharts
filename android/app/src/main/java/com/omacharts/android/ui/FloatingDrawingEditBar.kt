package com.omacharts.android.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.AddAlert
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.DeleteOutline
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.LockOpen
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.DrawingDto
import com.omacharts.android.data.isAlertableDrawing
import com.omacharts.android.data.parseHexColor
import kotlin.math.abs

private enum class EditBarPopover {
    NONE,
    COLOR_WHEEL,
    WIDTH,
    STYLE,
}

/**
 * Sleek, compact TradingView Floating Drawing Edit Pill:
 * `[●]  2px  —  |  [🔔 1]  |  [🔓]  [🗑]  [✕]`
 * - Uses Compose's empty `.pointerInput(Unit) {}` surface barrier (same pattern as Material3 Surface):
 *   blocks sibling hit-testing from leaking to the chart Canvas behind it WITHOUT consuming MOVE events,
 *   so child `.clickable` controls register reliably even on real finger taps with micro-movement.
 */
@Composable
fun FloatingDrawingEditBar(
    drawing: DrawingDto,
    armedAlertCount: Int,
    palette: OmaPalette,
    onColorChangeLive: (String) -> Unit,
    onColorCommit: () -> Unit,
    onUpdate: (DrawingDto) -> Unit,
    onSetAlarm: () -> Unit,
    onDelete: () -> Unit,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var openPopover by remember(drawing.id) { mutableStateOf(EditBarPopover.NONE) }
    val canAlarm = isAlertableDrawing(drawing)

    Column(
        modifier = modifier,
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        when (openPopover) {
            EditBarPopover.COLOR_WHEEL -> {
                ColorWheelPopover(
                    currentHex = drawing.color,
                    palette = palette,
                    onColorChange = onColorChangeLive,
                    onDone = {
                        onColorCommit()
                        openPopover = EditBarPopover.NONE
                    },
                )
            }
            EditBarPopover.WIDTH -> {
                Row(
                    modifier = Modifier
                        .clip(RoundedCornerShape(10.dp))
                        .background(palette.surface.copy(alpha = 0.98f))
                        .border(0.75.dp, palette.border, RoundedCornerShape(10.dp))
                        .pointerInput(Unit) {}
                        .padding(horizontal = 6.dp, vertical = 5.dp),
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    listOf(1f, 2f, 3f, 4f).forEach { w ->
                        val active = abs(drawing.lineWidth - w) < 0.55f
                        EditBarPopoverOption("${w.toInt()}px", active, palette) {
                            onUpdate(drawing.copy(lineWidth = w))
                            openPopover = EditBarPopover.NONE
                        }
                    }
                }
            }
            EditBarPopover.STYLE -> {
                Row(
                    modifier = Modifier
                        .clip(RoundedCornerShape(10.dp))
                        .background(palette.surface.copy(alpha = 0.98f))
                        .border(0.75.dp, palette.border, RoundedCornerShape(10.dp))
                        .pointerInput(Unit) {}
                        .padding(horizontal = 6.dp, vertical = 5.dp),
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    listOf("solid" to "Solid", "dashed" to "Dashed", "dotted" to "Dotted").forEach { (k, lbl) ->
                        EditBarPopoverOption(lbl, drawing.lineStyle == k, palette) {
                            onUpdate(drawing.copy(lineStyle = k))
                            openPopover = EditBarPopover.NONE
                        }
                    }
                }
            }
            EditBarPopover.NONE -> {}
        }

        Row(
            modifier = Modifier
                .shadow(8.dp, RoundedCornerShape(12.dp))
                .clip(RoundedCornerShape(12.dp))
                .background(palette.surface.copy(alpha = 0.97f))
                .border(0.75.dp, palette.border, RoundedCornerShape(12.dp))
                .pointerInput(Unit) {}
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 6.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(2.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            // Color Wheel trigger dot
            Box(
                modifier = Modifier
                    .size(width = 42.dp, height = 44.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .background(if (openPopover == EditBarPopover.COLOR_WHEEL) palette.accentSoft else Color.Transparent)
                    .semantics { contentDescription = "Drawing color" }
                    .clickable {
                        if (openPopover == EditBarPopover.COLOR_WHEEL) {
                            onColorCommit()
                            openPopover = EditBarPopover.NONE
                        } else {
                            openPopover = EditBarPopover.COLOR_WHEEL
                        }
                    },
                contentAlignment = Alignment.Center,
            ) {
                Box(
                    modifier = Modifier
                        .size(22.dp)
                        .clip(CircleShape)
                        .background(Color(parseHexColor(drawing.color)))
                        .border(
                            width = if (openPopover == EditBarPopover.COLOR_WHEEL) 2.5.dp else 1.25.dp,
                            color = if (openPopover == EditBarPopover.COLOR_WHEEL) palette.text else palette.border,
                            shape = CircleShape,
                        ),
                )
            }

            // Stroke Width trigger
            Box(
                modifier = Modifier
                    .defaultMinSize(minWidth = 44.dp, minHeight = 44.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .background(if (openPopover == EditBarPopover.WIDTH) palette.accentSoft else Color.Transparent)
                    .semantics { contentDescription = "Line width" }
                    .clickable {
                        if (openPopover == EditBarPopover.COLOR_WHEEL) onColorCommit()
                        openPopover = if (openPopover == EditBarPopover.WIDTH) EditBarPopover.NONE else EditBarPopover.WIDTH
                    }
                    .padding(horizontal = 7.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = "${drawing.lineWidth.toInt().coerceAtLeast(1)}px",
                    color = if (openPopover == EditBarPopover.WIDTH) palette.accent else palette.text,
                    fontFamily = FontFamily.Monospace,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                )
            }

            // Line Style trigger (crisp vector stroke preview replacing ASCII)
            Box(
                modifier = Modifier
                    .defaultMinSize(minWidth = 42.dp, minHeight = 44.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .background(if (openPopover == EditBarPopover.STYLE) palette.accentSoft else Color.Transparent)
                    .semantics { contentDescription = "Line style" }
                    .clickable {
                        if (openPopover == EditBarPopover.COLOR_WHEEL) onColorCommit()
                        openPopover = if (openPopover == EditBarPopover.STYLE) EditBarPopover.NONE else EditBarPopover.STYLE
                    }
                    .padding(horizontal = 8.dp),
                contentAlignment = Alignment.Center,
            ) {
                val strokeCol = if (openPopover == EditBarPopover.STYLE || drawing.lineStyle != "solid") {
                    palette.accent
                } else {
                    palette.textMuted
                }
                Canvas(modifier = Modifier.size(width = 24.dp, height = 14.dp)) {
                    val y = size.height * 0.5f
                    val eff = when (drawing.lineStyle) {
                        "dashed" -> PathEffect.dashPathEffect(floatArrayOf(10f, 8f), 0f)
                        "dotted" -> PathEffect.dashPathEffect(floatArrayOf(2.5f, 7.5f), 0f)
                        else -> null
                    }
                    drawLine(
                        color = strokeCol,
                        start = Offset(2f, y),
                        end = Offset(size.width - 2f, y),
                        strokeWidth = 2.4.dp.toPx(),
                        cap = StrokeCap.Round,
                        pathEffect = eff,
                    )
                }
            }

            if (canAlarm) {
                Box(Modifier.padding(horizontal = 2.dp).width(1.dp).height(20.dp).background(palette.border))
                val amber = palette.warning
                Row(
                    modifier = Modifier
                        .defaultMinSize(minWidth = 44.dp, minHeight = 44.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(if (armedAlertCount > 0) amber.copy(alpha = 0.18f) else Color.Transparent)
                        .clickable {
                            if (openPopover == EditBarPopover.COLOR_WHEEL) onColorCommit()
                            openPopover = EditBarPopover.NONE
                            onSetAlarm()
                        }
                        .padding(horizontal = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Icon(
                        imageVector = Icons.Outlined.AddAlert,
                        contentDescription = "Set Alarm on Drawing",
                        tint = if (armedAlertCount > 0) amber else palette.textMuted,
                        modifier = Modifier.size(22.dp),
                    )
                    if (armedAlertCount > 0) {
                        Text(
                            text = armedAlertCount.toString(),
                            color = amber,
                            fontFamily = FontFamily.Monospace,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                        )
                    }
                }
            }

            Box(Modifier.padding(horizontal = 2.dp).width(1.dp).height(20.dp).background(palette.border))

            // Lock toggle
            Box(
                modifier = Modifier
                    .size(width = 42.dp, height = 44.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .background(if (drawing.locked) palette.accentSoft else Color.Transparent)
                    .clickable { onUpdate(drawing.copy(locked = !drawing.locked)) },
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = if (drawing.locked) Icons.Outlined.Lock else Icons.Outlined.LockOpen,
                    contentDescription = if (drawing.locked) "Unlock drawing" else "Lock drawing",
                    tint = if (drawing.locked) palette.accent else palette.textMuted,
                    modifier = Modifier.size(22.dp),
                )
            }

            // Delete
            Box(
                modifier = Modifier
                    .size(width = 42.dp, height = 44.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .clickable(onClick = onDelete),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Outlined.DeleteOutline,
                    contentDescription = "Delete drawing",
                    tint = palette.down,
                    modifier = Modifier.size(22.dp),
                )
            }

            // Close
            Box(
                modifier = Modifier
                    .size(width = 42.dp, height = 44.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .clickable {
                        if (openPopover == EditBarPopover.COLOR_WHEEL) onColorCommit()
                        onClose()
                    },
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Outlined.Close,
                    contentDescription = "Close editor",
                    tint = palette.textMuted,
                    modifier = Modifier.size(21.dp),
                )
            }
        }
    }
}

@Composable
private fun EditBarPopoverOption(
    label: String,
    active: Boolean,
    palette: OmaPalette,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .defaultMinSize(minWidth = 50.dp, minHeight = 44.dp)
            .clip(RoundedCornerShape(8.dp))
            .background(if (active) palette.accentSoft else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = if (active) palette.accent else palette.text,
            fontSize = 14.5.sp,
            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
            maxLines = 1,
        )
    }
}
