package com.omacharts.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CandlestickChart
import androidx.compose.material.icons.outlined.DarkMode
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.material.icons.outlined.LightMode
import androidx.compose.material.icons.outlined.NotificationsNone
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.CandleDto
import com.omacharts.android.data.CandleStyleMode
import com.omacharts.android.data.MobileDrawingTool
import com.omacharts.android.data.StrikePriceSource
import com.omacharts.android.data.formatPrice
import com.omacharts.android.data.formatSignedPct

@Composable
internal fun ChartTopToolbar(
    isWideUnfolded: Boolean,
    marketKey: String,
    symbol: String,
    isStrike: Boolean,
    timeframe: String,
    topBarTimeframes: List<String>,
    lastBar: CandleDto?,
    decimals: Int,
    candleStyle: CandleStyleMode,
    priceSource: StrikePriceSource,
    showTimeframeSheet: Boolean,
    showIndicatorsSheet: Boolean,
    showAlertsSheet: Boolean,
    hasArmedAlerts: Boolean,
    showCompactDrawStrip: Boolean,
    activeTool: MobileDrawingTool,
    palette: OmaPalette,
    onOpenSymbolPicker: () -> Unit,
    onSelectTimeframe: (String) -> Unit,
    onOpenTimeframeSheet: () -> Unit,
    onCycleCandleStyle: () -> Unit,
    onCyclePriceSource: () -> Unit,
    onOpenIndicators: () -> Unit,
    onToggleCompactDrawStrip: () -> Unit,
    onOpenAlarms: () -> Unit,
    onCycleTheme: () -> Unit,
) {
    if (isWideUnfolded) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(52.dp)
                .background(palette.surface)
                .padding(horizontal = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(
                modifier = Modifier
                    .clip(RoundedCornerShape(6.dp))
                    .clickable(onClick = onOpenSymbolPicker)
                    .padding(horizontal = 8.dp, vertical = 7.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                AssetLogo(symbolOrKey = marketKey, size = 26.dp)
                Text(
                    text = symbol,
                    color = palette.text,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                )
                Icon(
                    imageVector = Icons.Outlined.KeyboardArrowDown,
                    contentDescription = "Change symbol",
                    tint = palette.textMuted,
                    modifier = Modifier.size(20.dp),
                )
            }

            ToolbarHairline(palette)

            Row(
                modifier = Modifier
                    .weight(1f)
                    .horizontalScroll(rememberScrollState()),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                topBarTimeframes.forEach { tf ->
                    FlatTimeframeTab(tf, tf == timeframe, palette) { onSelectTimeframe(tf) }
                }
                TimeframeMenuTrigger(
                    activeTimeframe = timeframe,
                    activeIsPinned = timeframe in topBarTimeframes,
                    open = showTimeframeSheet,
                    palette = palette,
                    onClick = onOpenTimeframeSheet,
                )
            }

            ToolbarHairline(palette)

            ToolbarIconButton(
                active = candleStyle != CandleStyleMode.CANDLES,
                palette = palette,
                onClick = onCycleCandleStyle,
            ) {
                Icon(
                    imageVector = Icons.Outlined.CandlestickChart,
                    contentDescription = candleStyle.label,
                    tint = if (candleStyle != CandleStyleMode.CANDLES) palette.accent else palette.textMuted,
                    modifier = Modifier.size(23.dp),
                )
            }

            Row(
                modifier = Modifier
                    .clip(RoundedCornerShape(6.dp))
                    .background(if (showIndicatorsSheet) palette.accentSoft else Color.Transparent)
                    .clickable(onClick = onOpenIndicators)
                    .padding(horizontal = 10.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(5.dp),
            ) {
                Text(
                    text = "fx",
                    color = if (showIndicatorsSheet) palette.accent else palette.text,
                    fontFamily = FontFamily.Serif,
                    fontStyle = FontStyle.Italic,
                    fontWeight = FontWeight.Bold,
                    fontSize = 17.sp,
                )
                Text(
                    text = "Indicators",
                    color = if (showIndicatorsSheet) palette.accent else palette.textMuted,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Medium,
                )
            }

            if (isStrike) {
                FlatTextAction(
                    label = priceSource.label,
                    active = priceSource != StrikePriceSource.MARK,
                    palette = palette,
                    onClick = onCyclePriceSource,
                )
            }

            ToolbarHairline(palette)

            ToolbarIconButton(
                active = showAlertsSheet || hasArmedAlerts,
                palette = palette,
                onClick = onOpenAlarms,
            ) {
                Icon(
                    imageVector = Icons.Outlined.NotificationsNone,
                    contentDescription = "Alarms",
                    tint = if (showAlertsSheet || hasArmedAlerts) palette.accent else palette.textMuted,
                    modifier = Modifier.size(23.dp),
                )
            }

            ToolbarIconButton(active = false, palette = palette, onClick = onCycleTheme) {
                Icon(
                    imageVector = if (palette.isLight) Icons.Outlined.LightMode else Icons.Outlined.DarkMode,
                    contentDescription = "Theme",
                    tint = palette.textMuted,
                    modifier = Modifier.size(22.dp),
                )
            }
        }
    } else {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(56.dp)
                .background(palette.surface)
                .padding(horizontal = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(
                modifier = Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(6.dp))
                    .clickable(onClick = onOpenSymbolPicker)
                    .padding(horizontal = 4.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                AssetLogo(symbolOrKey = marketKey, size = 28.dp)
                Column(modifier = Modifier.weight(1f, fill = false)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            text = symbol,
                            color = palette.text,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Icon(
                            imageVector = Icons.Outlined.KeyboardArrowDown,
                            contentDescription = null,
                            tint = palette.textMuted,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                    if (lastBar != null) {
                        val up = lastBar.close >= lastBar.open
                        val pct = if (lastBar.open > 0.0) ((lastBar.close - lastBar.open) / lastBar.open) * 100.0 else 0.0
                        Text(
                            text = "${formatPrice(lastBar.close, decimals)}  ${formatSignedPct(pct)}",
                            color = if (up) palette.up else palette.down,
                            fontFamily = FontFamily.Monospace,
                            fontSize = 12.5.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }

            ToolbarIconButton(
                active = showIndicatorsSheet,
                palette = palette,
                sizeDp = 40.dp,
                onClick = onOpenIndicators,
            ) {
                Text(
                    text = "fx",
                    color = if (showIndicatorsSheet) palette.accent else palette.text,
                    fontFamily = FontFamily.Serif,
                    fontStyle = FontStyle.Italic,
                    fontWeight = FontWeight.Bold,
                    fontSize = 18.sp,
                )
            }

            ToolbarIconButton(
                active = showCompactDrawStrip || activeTool != MobileDrawingTool.CURSOR,
                palette = palette,
                sizeDp = 40.dp,
                onClick = onToggleCompactDrawStrip,
            ) {
                Icon(
                    imageVector = Icons.Outlined.Edit,
                    contentDescription = "Draw",
                    tint = if (showCompactDrawStrip || activeTool != MobileDrawingTool.CURSOR) palette.accent else palette.textMuted,
                    modifier = Modifier.size(23.dp),
                )
            }

            ToolbarIconButton(
                active = showAlertsSheet || hasArmedAlerts,
                palette = palette,
                sizeDp = 40.dp,
                onClick = onOpenAlarms,
            ) {
                Icon(
                    imageVector = Icons.Outlined.NotificationsNone,
                    contentDescription = "Alarms",
                    tint = if (showAlertsSheet || hasArmedAlerts) palette.accent else palette.textMuted,
                    modifier = Modifier.size(23.dp),
                )
            }

            ToolbarIconButton(false, palette, sizeDp = 40.dp, onClick = onCycleTheme) {
                Icon(
                    imageVector = if (palette.isLight) Icons.Outlined.LightMode else Icons.Outlined.DarkMode,
                    contentDescription = "Theme",
                    tint = palette.textMuted,
                    modifier = Modifier.size(22.dp),
                )
            }
        }

        HorizontalDivider(color = palette.border, thickness = 0.5.dp)

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(40.dp)
                .background(palette.surface)
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            topBarTimeframes.forEach { tf ->
                FlatTimeframeTab(tf, tf == timeframe, palette) { onSelectTimeframe(tf) }
            }
            TimeframeMenuTrigger(
                activeTimeframe = timeframe,
                activeIsPinned = timeframe in topBarTimeframes,
                open = showTimeframeSheet,
                palette = palette,
                onClick = onOpenTimeframeSheet,
            )
            ToolbarHairline(palette)
            FlatTextAction(candleStyle.shortLabel, candleStyle != CandleStyleMode.CANDLES, palette, onCycleCandleStyle)
            if (isStrike) {
                FlatTextAction(priceSource.label, priceSource != StrikePriceSource.MARK, palette, onCyclePriceSource)
            }
        }
    }
}

@Composable
private fun ToolbarHairline(palette: OmaPalette) {
    Box(
        modifier = Modifier
            .padding(horizontal = 5.dp)
            .width(1.dp)
            .height(22.dp)
            .background(palette.border),
    )
}

@Composable
private fun ToolbarIconButton(
    active: Boolean,
    palette: OmaPalette,
    sizeDp: Dp = 42.dp,
    onClick: () -> Unit,
    content: @Composable () -> Unit,
) {
    Box(
        modifier = Modifier
            .size(sizeDp)
            .clip(RoundedCornerShape(7.dp))
            .background(if (active) palette.accentSoft else Color.Transparent)
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        content()
    }
}

@Composable
private fun FlatTimeframeTab(
    tf: String,
    active: Boolean,
    palette: OmaPalette,
    onClick: () -> Unit,
) {
    Column(
        modifier = Modifier
            .clip(RoundedCornerShape(5.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 9.dp, vertical = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = tf,
            color = if (active) palette.accent else palette.textMuted,
            fontSize = 14.sp,
            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
            maxLines = 1,
        )
        if (active) {
            Spacer(Modifier.height(2.dp))
            Box(
                modifier = Modifier
                    .width(18.dp)
                    .height(2.5.dp)
                    .clip(RoundedCornerShape(1.5.dp))
                    .background(palette.accent),
            )
        }
    }
}

@Composable
private fun TimeframeMenuTrigger(
    activeTimeframe: String,
    activeIsPinned: Boolean,
    open: Boolean,
    palette: OmaPalette,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(5.dp))
            .background(if (open || !activeIsPinned) palette.accentSoft else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = if (activeIsPinned) 6.dp else 9.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        if (!activeIsPinned) {
            Text(
                text = activeTimeframe,
                color = palette.accent,
                fontSize = 14.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
            )
        }
        Icon(
            imageVector = Icons.Outlined.KeyboardArrowDown,
            contentDescription = "Select timeframe",
            tint = if (open || !activeIsPinned) palette.accent else palette.textMuted,
            modifier = Modifier.size(20.dp),
        )
    }
}

@Composable
private fun FlatTextAction(
    label: String,
    active: Boolean,
    palette: OmaPalette,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(5.dp))
            .background(if (active) palette.accentSoft else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 9.dp, vertical = 6.dp),
    ) {
        Text(
            text = label,
            color = if (active) palette.accent else palette.textMuted,
            fontSize = 13.5.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
        )
    }
}
