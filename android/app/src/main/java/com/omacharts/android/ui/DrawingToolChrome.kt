package com.omacharts.android.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Undo
import androidx.compose.material.icons.outlined.AddAlert
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.DeleteOutline
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.LockOpen
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.DrawingDto
import com.omacharts.android.data.MagnetMode
import com.omacharts.android.data.MobileDrawingTool
import com.omacharts.android.data.isAlertableDrawing
import com.omacharts.android.data.parseHexColor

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

/** Crisp vector TradingView-authentic icon for every single drawing tool (sharp at any DPI). */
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

/** Crisp vector horseshoe Magnet icon (zero letter "U" hacks). */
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

/**
 * Grouped TradingView Left Drawing Rail (fits 100% cleanly on screen with zero overflow/clipping!).
 * Tap a group icon to use its active tool; tap again to open its floating sub-tool flyout.
 */
@Composable
fun AdaptiveGroupedDrawingRail(
    activeTool: MobileDrawingTool,
    openFlyoutGroup: DrawingToolGroup?,
    magnetMode: MagnetMode,
    canUndo: Boolean,
    drawingCount: Int,
    palette: OmaPalette,
    onSelectTool: (MobileDrawingTool) -> Unit,
    onToggleFlyout: (DrawingToolGroup?) -> Unit,
    onCycleMagnet: () -> Unit,
    onUndo: () -> Unit,
    onClearAll: () -> Unit,
) {
    val groupDefault = remember {
        mutableStateMapOf(
            DrawingToolGroup.CURSOR to MobileDrawingTool.CURSOR,
            DrawingToolGroup.LINES to MobileDrawingTool.TRENDLINE,
            DrawingToolGroup.FIB_RISK to MobileDrawingTool.FIB,
            DrawingToolGroup.SHAPES to MobileDrawingTool.RECT,
            DrawingToolGroup.TEXT to MobileDrawingTool.TEXT,
            DrawingToolGroup.MEASURE to MobileDrawingTool.MEASURE,
        )
    }
    // Keep group representative synced to activeTool
    DrawingToolGroup.entries.firstOrNull { activeTool in it.tools }?.let { grp ->
        groupDefault[grp] = activeTool
    }

    Column(
        modifier = Modifier
            .width(52.dp)
            .fillMaxHeight()
            .background(palette.surface)
            .padding(vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        DrawingToolGroup.entries.forEach { group ->
            val shownTool = groupDefault[group] ?: group.tools.first()
            val isGroupActive = activeTool in group.tools
            val isFlyoutOpen = openFlyoutGroup == group
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(RoundedCornerShape(7.dp))
                    .background(if (isGroupActive || isFlyoutOpen) palette.accentSoft else Color.Transparent)
                    .clickable {
                        if (group.hasFlyout && isGroupActive) {
                            onToggleFlyout(if (isFlyoutOpen) null else group)
                        } else {
                            onSelectTool(shownTool)
                            onToggleFlyout(null)
                        }
                    },
                contentAlignment = Alignment.Center,
            ) {
                DrawingToolVectorIcon(
                    tool = shownTool,
                    tint = if (isGroupActive || isFlyoutOpen) palette.accent else palette.textMuted,
                    modifier = Modifier.size(24.dp),
                )
                if (group.hasFlyout) {
                    // Subtle TradingView corner triangle indicating expandable tool group
                    Canvas(
                        modifier = Modifier
                            .align(Alignment.BottomEnd)
                            .padding(4.dp)
                            .size(6.5.dp),
                    ) {
                        val tri = Path().apply {
                            moveTo(size.width, 0f)
                            lineTo(size.width, size.height)
                            lineTo(0f, size.height)
                            close()
                        }
                        drawPath(tri, if (isGroupActive) palette.accent else palette.textMuted.copy(alpha = 0.55f))
                    }
                }
            }
        }

        HorizontalDivider(
            color = palette.border,
            thickness = 0.5.dp,
            modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
        )

        // Magnet snap toggle (clean vector horseshoe)
        Box(
            modifier = Modifier
                .size(44.dp)
                .clip(RoundedCornerShape(7.dp))
                .background(if (magnetMode != MagnetMode.OFF) palette.accentSoft else Color.Transparent)
                .clickable(onClick = onCycleMagnet),
            contentAlignment = Alignment.Center,
        ) {
            MagnetVectorIcon(
                mode = magnetMode,
                tint = if (magnetMode != MagnetMode.OFF) palette.accent else palette.textMuted,
            )
        }

        // Undo
        Box(
            modifier = Modifier
                .size(44.dp)
                .clip(RoundedCornerShape(7.dp))
                .clickable(enabled = canUndo, onClick = onUndo),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = Icons.AutoMirrored.Outlined.Undo,
                contentDescription = "Undo",
                tint = if (canUndo) palette.text else palette.textMuted.copy(alpha = 0.3f),
                modifier = Modifier.size(23.dp),
            )
        }

        // Clear all drawings
        if (drawingCount > 0) {
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(RoundedCornerShape(7.dp))
                    .clickable(onClick = onClearAll),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Outlined.DeleteOutline,
                    contentDescription = "Clear drawings",
                    tint = palette.textMuted,
                    modifier = Modifier.size(23.dp),
                )
            }
        }
    }
}

/** Crisp TradingView Floating Flyout Menu for grouped drawing tools. */
@Composable
fun DrawingToolFlyoutMenu(
    group: DrawingToolGroup,
    activeTool: MobileDrawingTool,
    palette: OmaPalette,
    onSelect: (MobileDrawingTool) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .width(216.dp)
            .clip(RoundedCornerShape(8.dp))
            .background(palette.surface)
            .border(0.5.dp, palette.border, RoundedCornerShape(8.dp))
            .pointerInput(Unit) {}
            .padding(vertical = 5.dp),
    ) {
        Text(
            text = group.label.uppercase(),
            color = palette.textMuted,
            fontSize = 11.5.sp,
            fontWeight = FontWeight.Medium,
            letterSpacing = 0.6.sp,
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp),
        )
        group.tools.forEach { tool ->
            val cur = tool == activeTool
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(if (cur) palette.accentSoft else Color.Transparent)
                    .clickable { onSelect(tool) }
                    .padding(horizontal = 14.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                DrawingToolVectorIcon(
                    tool = tool,
                    tint = if (cur) palette.accent else palette.textMuted,
                    modifier = Modifier.size(22.dp),
                )
                Text(
                    text = tool.label,
                    color = if (cur) palette.accent else palette.text,
                    fontSize = 15.sp,
                    fontWeight = if (cur) FontWeight.SemiBold else FontWeight.Normal,
                )
            }
        }
    }
}

/** Flat borderless compact drawing strip for narrow portrait cover screen. */
@Composable
fun CompactDrawingStrip(
    activeTool: MobileDrawingTool,
    magnetMode: MagnetMode,
    canUndo: Boolean,
    drawingCount: Int,
    statusHint: String?,
    palette: OmaPalette,
    onSelectTool: (MobileDrawingTool) -> Unit,
    onCycleMagnet: () -> Unit,
    onUndo: () -> Unit,
    onClearAll: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(palette.surface),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 6.dp, vertical = 5.dp),
            horizontalArrangement = Arrangement.spacedBy(3.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            MobileDrawingTool.entries.forEach { tool ->
                val cur = activeTool == tool
                Box(
                    modifier = Modifier
                        .size(44.dp)
                        .clip(RoundedCornerShape(7.dp))
                        .background(if (cur) palette.accentSoft else Color.Transparent)
                        .clickable { onSelectTool(tool) },
                    contentAlignment = Alignment.Center,
                ) {
                    DrawingToolVectorIcon(
                        tool = tool,
                        tint = if (cur) palette.accent else palette.textMuted,
                        modifier = Modifier.size(23.dp),
                    )
                }
            }
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(RoundedCornerShape(7.dp))
                    .background(if (magnetMode != MagnetMode.OFF) palette.accentSoft else Color.Transparent)
                    .clickable(onClick = onCycleMagnet),
                contentAlignment = Alignment.Center,
            ) {
                MagnetVectorIcon(magnetMode, if (magnetMode != MagnetMode.OFF) palette.accent else palette.textMuted)
            }
            if (canUndo) {
                Box(
                    modifier = Modifier
                        .size(44.dp)
                        .clip(RoundedCornerShape(7.dp))
                        .clickable(onClick = onUndo),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(Icons.AutoMirrored.Outlined.Undo, "Undo", tint = palette.text, modifier = Modifier.size(22.dp))
                }
            }
            if (drawingCount > 0) {
                Box(
                    modifier = Modifier
                        .size(44.dp)
                        .clip(RoundedCornerShape(7.dp))
                        .clickable(onClick = onClearAll),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(Icons.Outlined.DeleteOutline, "Clear", tint = palette.down, modifier = Modifier.size(22.dp))
                }
            }
        }
        if (statusHint != null) {
            Text(
                text = statusHint,
                color = palette.accent,
                fontSize = 13.sp,
                modifier = Modifier.padding(horizontal = 12.dp, vertical = 4.dp),
            )
        }
    }
}

private enum class EditBarPopover {
    NONE,
    COLOR_WHEEL,
    WIDTH,
    STYLE,
}

/**
 * Sleek, compact TradingView Floating Drawing Edit Pill:
 * `[●]  2px  —  |  [🔔 1]  |  [🔓]  [🗑]  [✕]`
 * - Uses Compose's empty `.pointerInput(Unit) {}` surface barrier (the same mechanism Material3 Surface uses):
 *   stops sibling hit-testing from ever leaking to the chart Canvas behind it, WITHOUT consuming MOVE events
 *   so child `.clickable` buttons register 100% reliably even on real finger taps with micro-movement.
 * - Spans full chart+axis width so all 7 controls keep comfortable 42–54dp × 44dp hit targets with zero clipping.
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
                        val active = kotlin.math.abs(drawing.lineWidth - w) < 0.55f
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
                .clip(RoundedCornerShape(12.dp))
                .background(palette.surface.copy(alpha = 0.96f))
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

            // Line Style trigger
            Box(
                modifier = Modifier
                    .defaultMinSize(minWidth = 40.dp, minHeight = 44.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .background(if (openPopover == EditBarPopover.STYLE) palette.accentSoft else Color.Transparent)
                    .semantics { contentDescription = "Line style" }
                    .clickable {
                        if (openPopover == EditBarPopover.COLOR_WHEEL) onColorCommit()
                        openPopover = if (openPopover == EditBarPopover.STYLE) EditBarPopover.NONE else EditBarPopover.STYLE
                    }
                    .padding(horizontal = 7.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = when (drawing.lineStyle) {
                        "dashed" -> "- -"
                        "dotted" -> "···"
                        else -> "—"
                    },
                    color = if (openPopover == EditBarPopover.STYLE || drawing.lineStyle != "solid") palette.accent else palette.textMuted,
                    fontFamily = FontFamily.Monospace,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                )
            }

            if (canAlarm) {
                Box(Modifier.padding(horizontal = 2.dp).width(1.dp).height(20.dp).background(palette.border))
                val amber = Color(0xFFF59E0B)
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

/** Clean flat borderless button chip (no heavy AI outline soup). */
@Composable
fun SmallPillChip(
    label: String,
    active: Boolean,
    palette: OmaPalette,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(6.dp))
            .background(if (active) palette.accentSoft else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 11.dp, vertical = 7.dp),
    ) {
        Text(
            text = label,
            color = if (active) palette.accent else palette.textMuted,
            fontSize = 13.5.sp,
            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
            maxLines = 1,
        )
    }
}
