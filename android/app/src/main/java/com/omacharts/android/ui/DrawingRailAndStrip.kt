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
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Undo
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.DeleteOutline
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.MagnetMode
import com.omacharts.android.data.MobileDrawingTool

/**
 * Grouped TradingView Left Drawing Rail for unfolded / tablet screens.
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
    // Sync representative tool cleanly in an effect (never mutate snapshot state during composition)
    LaunchedEffect(activeTool) {
        DrawingToolGroup.entries.firstOrNull { activeTool in it.tools }?.let { grp ->
            groupDefault[grp] = activeTool
        }
    }

    Column(
        modifier = Modifier
            .width(52.dp)
            .fillMaxHeight()
            .background(palette.surface)
            .verticalScroll(rememberScrollState())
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
    val flyoutShape = RoundedCornerShape(10.dp)
    Column(
        modifier = modifier
            .width(220.dp)
            .shadow(10.dp, flyoutShape)
            .clip(flyoutShape)
            .background(palette.surfaceElevated)
            .border(0.75.dp, palette.border, flyoutShape)
            .pointerInput(Unit) {}
            .padding(vertical = 6.dp),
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
                    .padding(horizontal = 3.dp)
                    .width(0.75.dp)
                    .height(24.dp)
                    .background(palette.border),
            )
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
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(palette.accentSoft.copy(alpha = 0.55f))
                    .padding(horizontal = 12.dp, vertical = 5.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = statusHint,
                    color = palette.accent,
                    fontSize = 12.5.sp,
                    fontWeight = FontWeight.Medium,
                    modifier = Modifier.weight(1f),
                )
                Box(
                    modifier = Modifier
                        .size(26.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .clickable { onSelectTool(MobileDrawingTool.CURSOR) },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Outlined.Close,
                        contentDescription = "Exit drawing tool",
                        tint = palette.accent,
                        modifier = Modifier.size(16.dp),
                    )
                }
            }
        }
    }
}
