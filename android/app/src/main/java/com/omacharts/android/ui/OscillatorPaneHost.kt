package com.omacharts.android.ui

import android.graphics.Paint
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.ChartBundleDto
import com.omacharts.android.data.IndicatorConfigDto
import com.omacharts.android.data.formatPrice

private val OSC_HEADER_HEIGHT = 28.dp

/** Normalized vertical tick for oscillator right-axis alignment (fraction 0 = top, 1 = bottom). */
internal data class OscillatorAxisTick(
    val fractionFromTop: Float,
    val label: String,
)

private fun rangeTicks(yMin: Double, yMax: Double, pairs: List<Pair<Double, String>>): List<OscillatorAxisTick> {
    val span = (yMax - yMin).coerceAtLeast(1e-9)
    return pairs.map { (v, lbl) ->
        val frac = (1.0 - (v - yMin) / span).toFloat().coerceIn(0.05f, 0.95f)
        OscillatorAxisTick(frac, lbl)
    }
}

private val VMC_AXIS_TICKS = rangeTicks(
    VMC_Y_MIN,
    VMC_Y_MAX,
    listOf(100.0 to "+100", 60.0 to "+60", 0.0 to "0", -60.0 to "-60"),
)
private val RSI_AXIS_TICKS = rangeTicks(0.0, 100.0, listOf(70.0 to "70", 50.0 to "50", 30.0 to "30"))
private val STOCH_AXIS_TICKS = rangeTicks(0.0, 100.0, listOf(80.0 to "80", 50.0 to "50", 20.0 to "20"))
private val ADX_AXIS_TICKS = rangeTicks(0.0, 100.0, listOf(60.0 to "60", 25.0 to "25", 0.0 to "0"))
private val SYM_AXIS_TICKS = listOf(
    OscillatorAxisTick(0.12f, "+"),
    OscillatorAxisTick(0.50f, "0"),
    OscillatorAxisTick(0.88f, "-"),
)
private val HILO_AXIS_TICKS = listOf(OscillatorAxisTick(0.14f, "Hi"), OscillatorAxisTick(0.86f, "Lo"))
private val PLUS_MINUS_TICKS = listOf(OscillatorAxisTick(0.14f, "+"), OscillatorAxisTick(0.86f, "-"))

/**
 * Renders all enabled oscillator sub-panes below the main price chart.
 * Each pane owns a dedicated [OSC_HEADER_HEIGHT] header strip strictly ABOVE its plot Canvas so
 * waveforms, reference lines (+100 white VMC line), and divergence dots (+106 red dots) NEVER
 * collide with the title, settings gear, or close button.
 */
@Composable
internal fun ColumnScope.OscillatorPanesHost(
    data: ChartBundleDto,
    cfg: IndicatorConfigDto,
    viewport: ChartViewportState,
    crosshairIdx: Int? = null,
    oscWeight: Float,
    decimals: Int,
    palette: OmaPalette,
    drawCache: ChartDrawCache,
    gestureBridge: OscillatorGestureBridge? = null,
    onInspectIndicator: (String) -> Unit,
    onUpdateConfig: (IndicatorConfigDto) -> Unit,
) {
    if (cfg.vmc.enabled) {
        HorizontalDivider(color = palette.border, thickness = 0.5.dp)
        OscillatorPaneRow(
            title = "VMC Cipher B",
            palette = palette,
            drawCache = drawCache,
            modifier = Modifier.fillMaxWidth().weight(oscWeight),
            axisTicks = VMC_AXIS_TICKS,
            viewport = viewport,
            crosshairIdx = crosshairIdx,
            gestureBridge = gestureBridge,
            onSettings = { onInspectIndicator("vmc") },
            onClose = { onUpdateConfig(cfg.copy(vmc = cfg.vmc.copy(enabled = false))) },
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                drawVmcPane(drawCache, data, viewport.visStart, viewport.visCount)
            }
        }
    }
    if (cfg.rsiPane.enabled) {
        HorizontalDivider(color = palette.border, thickness = 0.5.dp)
        val shownRsi = crosshairIdx?.let { data.rsiPane.rsi.getOrNull(it) } ?: data.rsiPane.rsi.lastOrNull()
        OscillatorPaneRow(
            title = "RSI (${cfg.rsiPane.period})",
            valueBadge = shownRsi?.let { "%.1f".format(it) },
            palette = palette,
            drawCache = drawCache,
            modifier = Modifier.fillMaxWidth().weight(oscWeight),
            axisTicks = RSI_AXIS_TICKS,
            viewport = viewport,
            crosshairIdx = crosshairIdx,
            gestureBridge = gestureBridge,
            onSettings = { onInspectIndicator("rsi") },
            onClose = { onUpdateConfig(cfg.copy(rsiPane = cfg.rsiPane.copy(enabled = false))) },
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                drawRsiPane(drawCache, data, viewport.visStart, viewport.visCount, palette)
            }
        }
    }
    if (cfg.macd.enabled) {
        HorizontalDivider(color = palette.border, thickness = 0.5.dp)
        OscillatorPaneRow(
            title = "MACD (${cfg.macd.fastLen}, ${cfg.macd.slowLen}, ${cfg.macd.signalLen})",
            palette = palette,
            drawCache = drawCache,
            modifier = Modifier.fillMaxWidth().weight(oscWeight),
            axisTicks = SYM_AXIS_TICKS,
            viewport = viewport,
            crosshairIdx = crosshairIdx,
            gestureBridge = gestureBridge,
            onSettings = { onInspectIndicator("macd") },
            onClose = { onUpdateConfig(cfg.copy(macd = cfg.macd.copy(enabled = false))) },
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                drawMacdPane(drawCache, data, viewport.visStart, viewport.visCount, palette)
            }
        }
    }
    if (cfg.stochRsiPane.enabled) {
        HorizontalDivider(color = palette.border, thickness = 0.5.dp)
        OscillatorPaneRow(
            title = "StochRSI (${cfg.stochRsiPane.rsiLen}, ${cfg.stochRsiPane.stochLen})",
            palette = palette,
            drawCache = drawCache,
            modifier = Modifier.fillMaxWidth().weight(oscWeight),
            axisTicks = STOCH_AXIS_TICKS,
            viewport = viewport,
            crosshairIdx = crosshairIdx,
            gestureBridge = gestureBridge,
            onSettings = { onInspectIndicator("stochrsi") },
            onClose = { onUpdateConfig(cfg.copy(stochRsiPane = cfg.stochRsiPane.copy(enabled = false))) },
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                drawStochRsiPane(drawCache, data, viewport.visStart, viewport.visCount, palette)
            }
        }
    }
    if (cfg.squeeze.enabled) {
        HorizontalDivider(color = palette.border, thickness = 0.5.dp)
        OscillatorPaneRow(
            title = "Squeeze Momentum",
            palette = palette,
            drawCache = drawCache,
            modifier = Modifier.fillMaxWidth().weight(oscWeight),
            axisTicks = SYM_AXIS_TICKS,
            viewport = viewport,
            crosshairIdx = crosshairIdx,
            gestureBridge = gestureBridge,
            onSettings = { onInspectIndicator("squeeze") },
            onClose = { onUpdateConfig(cfg.copy(squeeze = cfg.squeeze.copy(enabled = false))) },
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                drawSqueezePane(data, viewport.visStart, viewport.visCount, palette)
            }
        }
    }
    if (cfg.atr.enabled) {
        HorizontalDivider(color = palette.border, thickness = 0.5.dp)
        val shownAtr = crosshairIdx?.let { data.atr.getOrNull(it) } ?: data.atr.lastOrNull()
        OscillatorPaneRow(
            title = "ATR (${cfg.atr.period})",
            valueBadge = shownAtr?.let { formatPrice(it, decimals) },
            palette = palette,
            drawCache = drawCache,
            modifier = Modifier.fillMaxWidth().weight(oscWeight),
            axisTicks = HILO_AXIS_TICKS,
            viewport = viewport,
            crosshairIdx = crosshairIdx,
            gestureBridge = gestureBridge,
            onSettings = { onInspectIndicator("atr") },
            onClose = { onUpdateConfig(cfg.copy(atr = cfg.atr.copy(enabled = false))) },
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                drawAtrPane(drawCache, data, viewport.visStart, viewport.visCount)
            }
        }
    }
    if (cfg.adx.enabled) {
        HorizontalDivider(color = palette.border, thickness = 0.5.dp)
        val shownAdx = crosshairIdx?.let { data.adx.adx.getOrNull(it) } ?: data.adx.adx.lastOrNull()
        OscillatorPaneRow(
            title = "ADX (${cfg.adx.period})",
            valueBadge = shownAdx?.let { "%.1f".format(it) },
            palette = palette,
            drawCache = drawCache,
            modifier = Modifier.fillMaxWidth().weight(oscWeight),
            axisTicks = ADX_AXIS_TICKS,
            viewport = viewport,
            crosshairIdx = crosshairIdx,
            gestureBridge = gestureBridge,
            onSettings = { onInspectIndicator("adx") },
            onClose = { onUpdateConfig(cfg.copy(adx = cfg.adx.copy(enabled = false))) },
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                drawAdxPane(drawCache, data, viewport.visStart, viewport.visCount, palette)
            }
        }
    }
    if (cfg.cvd.enabled) {
        HorizontalDivider(color = palette.border, thickness = 0.5.dp)
        OscillatorPaneRow(
            title = "CVD",
            palette = palette,
            drawCache = drawCache,
            modifier = Modifier.fillMaxWidth().weight(oscWeight),
            axisTicks = PLUS_MINUS_TICKS,
            viewport = viewport,
            crosshairIdx = crosshairIdx,
            gestureBridge = gestureBridge,
            onSettings = { onInspectIndicator("cvd") },
            onClose = { onUpdateConfig(cfg.copy(cvd = cfg.cvd.copy(enabled = false))) },
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                drawCvdPane(drawCache, data, viewport.visStart, viewport.visCount, palette)
            }
        }
    }
}

@Composable
internal fun OscillatorPaneRow(
    title: String,
    valueBadge: String? = null,
    palette: OmaPalette,
    drawCache: ChartDrawCache,
    modifier: Modifier,
    axisTicks: List<OscillatorAxisTick>,
    viewport: ChartViewportState? = null,
    crosshairIdx: Int? = null,
    gestureBridge: OscillatorGestureBridge? = null,
    onSettings: () -> Unit,
    onClose: () -> Unit,
    content: @Composable () -> Unit,
) {
    Row(modifier = modifier) {
        // Left plot column: dedicated non-overlapping header strip ABOVE the interactive plot canvas
        Column(modifier = Modifier.weight(1f).fillMaxHeight()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(OSC_HEADER_HEIGHT)
                    .background(palette.surface.copy(alpha = 0.52f))
                    .padding(start = 8.dp, end = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = title,
                    color = palette.textMuted,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (!valueBadge.isNullOrBlank()) {
                    Text(
                        text = valueBadge,
                        color = palette.text,
                        style = TNUM_STYLE,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                    )
                }
                Box(
                    modifier = Modifier
                        .size(width = 34.dp, height = OSC_HEADER_HEIGHT)
                        .clip(RoundedCornerShape(6.dp))
                        .clickable(onClick = onSettings),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Outlined.Settings,
                        contentDescription = "Settings",
                        tint = palette.textMuted.copy(alpha = 0.85f),
                        modifier = Modifier.size(17.dp),
                    )
                }
                Box(
                    modifier = Modifier
                        .size(width = 34.dp, height = OSC_HEADER_HEIGHT)
                        .clip(RoundedCornerShape(6.dp))
                        .clickable(onClick = onClose),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Outlined.Close,
                        contentDescription = "Remove",
                        tint = palette.textMuted.copy(alpha = 0.85f),
                        modifier = Modifier.size(17.dp),
                    )
                }
            }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .clipToBounds()
                    .then(if (gestureBridge != null) Modifier.oscillatorCanvasGestures(gestureBridge) else Modifier)
                    .drawWithContent {
                        drawContent()
                        val cxIdx = crosshairIdx
                        if (cxIdx != null && viewport != null && viewport.visCount > 1e-6) {
                            val cx = (((cxIdx.toDouble() - viewport.visStart) / viewport.visCount) * size.width).toFloat()
                            if (cx in 0f..size.width) {
                                drawLine(
                                    color = palette.textMuted.copy(alpha = 0.78f),
                                    start = Offset(cx, 0f),
                                    end = Offset(cx, size.height),
                                    strokeWidth = 1.5f,
                                    pathEffect = ChartDrawCache.DASH_8_6,
                                )
                            }
                        }
                    },
            ) {
                content()
            }
        }

        // Right Y-axis column: matches header spacer height so labels align 1:1 with real horizontal lines!
        Column(
            modifier = Modifier
                .width(Y_AXIS_WIDTH)
                .fillMaxHeight()
                .background(palette.surface)
                .border(0.5.dp, palette.border),
        ) {
            Box(modifier = Modifier.fillMaxWidth().height(OSC_HEADER_HEIGHT))
            Canvas(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .clipToBounds(),
            ) {
                val paint = drawCache.axisTextPaint
                paint.textSize = 10.5.sp.toPx()
                paint.textAlign = Paint.Align.RIGHT
                paint.typeface = android.graphics.Typeface.MONOSPACE
                paint.color = palette.textMuted.toArgb()
                val rightX = size.width - 5.dp.toPx()
                val fm = paint.fontMetrics
                val baselineShift = -(fm.ascent + fm.descent) * 0.5f
                val pad = 7.dp.toPx()
                val maxY = (size.height - pad).coerceAtLeast(pad)
                for (tick in axisTicks) {
                    val y = (tick.fractionFromTop * size.height).coerceIn(pad, maxY)
                    drawContext.canvas.nativeCanvas.drawText(tick.label, rightX, y + baselineShift, paint)
                }
            }
        }
    }
}
