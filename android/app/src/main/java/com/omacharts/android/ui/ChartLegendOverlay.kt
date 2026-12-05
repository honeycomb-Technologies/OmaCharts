package com.omacharts.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.CandleDto
import com.omacharts.android.data.ChartBundleDto
import com.omacharts.android.data.DynamicVrvpResult
import com.omacharts.android.data.formatBarTimestamp
import com.omacharts.android.data.formatPrice
import com.omacharts.android.data.parseHexColor

@Composable
internal fun ChartLegendOverlay(
    symbol: String,
    timeframe: String,
    isWideUnfolded: Boolean,
    data: ChartBundleDto,
    activeCandles: List<CandleDto>,
    lastBar: CandleDto?,
    crosshairIdx: Int?,
    dynamicVrvp: DynamicVrvpResult?,
    loadingHistory: Boolean,
    decimals: Int,
    palette: OmaPalette,
    onInspectIndicator: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val cfg = data.indicators
    val skyCol = if (palette.isLight) Color(0xFF0284C7) else Color(0xFF38BDF8)
    val bbCol = if (palette.isLight) Color(0xFF7C3AED) else Color(0xFFA78BFA)

    Column(
        modifier = modifier
            .padding(horizontal = 6.dp, vertical = 5.dp)
            .clip(RoundedCornerShape(8.dp))
            .background(palette.bg.copy(alpha = if (palette.isLight) 0.84f else 0.76f))
            .border(0.5.dp, palette.border.copy(alpha = 0.45f), RoundedCornerShape(8.dp))
            .padding(horizontal = 8.dp, vertical = 5.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        val inspected = crosshairIdx?.let { activeCandles.getOrNull(it) } ?: lastBar
        if (inspected != null) {
            val barUp = inspected.close >= inspected.open
            val valCol = if (barUp) palette.up else palette.down
            Row(
                modifier = Modifier.horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(7.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (crosshairIdx != null) {
                    Text(
                        text = formatBarTimestamp(inspected.time),
                        color = palette.text,
                        style = TNUM_STYLE,
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                } else if (isWideUnfolded) {
                    Text(
                        text = "$symbol · $timeframe",
                        color = palette.text,
                        fontSize = 12.5.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
                OhlcItem("O", formatPrice(inspected.open, decimals), palette.textMuted, valCol)
                OhlcItem("H", formatPrice(inspected.high, decimals), palette.textMuted, valCol)
                OhlcItem("L", formatPrice(inspected.low, decimals), palette.textMuted, valCol)
                OhlcItem("C", formatPrice(inspected.close, decimals), palette.textMuted, valCol)
            }
        }

        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val visEmas = data.emas.filter { it.visible && it.values.isNotEmpty() }
            if (visEmas.isNotEmpty()) {
                val idx = crosshairIdx ?: activeCandles.lastIndex
                Row(
                    modifier = Modifier
                        .clickable { onInspectIndicator("ema") }
                        .padding(vertical = 2.dp),
                    horizontalArrangement = Arrangement.spacedBy(7.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    visEmas.take(3).forEach { ema ->
                        val v = ema.values.getOrNull(idx)
                        val c = if (ema.color.equals("#FFFFFF", true)) palette.emaSlow
                        else Color(parseHexColor(ema.color, 0xFFEF4444))
                        Text(
                            text = "EMA${ema.period} ${v?.let { formatPrice(it, decimals) } ?: ""}",
                            color = c,
                            style = TNUM_STYLE,
                            fontSize = 11.5.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                }
            }
            if (cfg.smas.any { it.visible }) {
                LegendTextLink("SMA", palette.warning) { onInspectIndicator("sma") }
            }
            if (cfg.vrvp.enabled) {
                val srcTag = if (dynamicVrvp?.usedGlobalVolume == true) "GLB" else "NAT"
                val layoutTag = if (cfg.vrvp.rowsLayout == "ticks-per-row") "${cfg.vrvp.ticksPerRow}T" else "${cfg.vrvp.rowCount}"
                LegendTextLink("VRVP $layoutTag $srcTag", palette.textMuted) { onInspectIndicator("vrvp") }
            }
            if (cfg.bollinger.enabled) LegendTextLink("BB ${cfg.bollinger.period}", bbCol) { onInspectIndicator("bollinger") }
            if (cfg.vwap.enabled) LegendTextLink("VWAP", palette.warning) { onInspectIndicator("vwap") }
            if (cfg.supertrend.enabled) LegendTextLink("Supertrend", palette.up) { onInspectIndicator("supertrend") }
            if (cfg.ichimoku.enabled) LegendTextLink("Ichimoku", skyCol) { onInspectIndicator("ichimoku") }
            if (cfg.psar.enabled) LegendTextLink("SAR", palette.up) { onInspectIndicator("psar") }
            if (cfg.keltner.enabled) LegendTextLink("KC", skyCol) { onInspectIndicator("keltner") }
            if (loadingHistory) LegendTextLink("Loading history…", palette.accent) {}
        }
    }
}

@Composable
private fun OhlcItem(label: String, value: String, labelCol: Color, valCol: Color) {
    Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(label, color = labelCol, fontSize = 11.sp, fontWeight = FontWeight.Medium)
        Text(value, color = valCol, style = TNUM_STYLE, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
    }
}

@Composable
private fun LegendTextLink(text: String, color: Color, onClick: () -> Unit) {
    Text(
        text = text,
        color = color,
        style = TNUM_STYLE,
        fontSize = 11.5.sp,
        fontWeight = FontWeight.Medium,
        modifier = Modifier
            .clickable(onClick = onClick)
            .padding(vertical = 2.dp),
    )
}
