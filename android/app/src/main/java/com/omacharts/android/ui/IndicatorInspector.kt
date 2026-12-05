package com.omacharts.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.EmaConfigDto
import com.omacharts.android.data.IndicatorConfigDto
import com.omacharts.android.data.SmaConfigDto
import com.omacharts.android.data.parseHexColor

private fun resolvedSeriesLabelColor(hex: String, palette: OmaPalette): Color {
    val clean = hex.trim()
    if (palette.isLight && (clean.equals("#FFFFFF", ignoreCase = true) || clean.equals("#FFF", ignoreCase = true))) {
        return palette.emaSlow
    }
    return Color(parseHexColor(clean))
}

@Composable
private fun InspectorSectionLabel(text: String, palette: OmaPalette) {
    Text(
        text = text.uppercase(),
        color = palette.textMuted,
        fontSize = 11.5.sp,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = 0.75.sp,
    )
}

@Composable
internal fun IndicatorInspectorView(
    id: String,
    config: IndicatorConfigDto,
    palette: OmaPalette,
    onChange: (IndicatorConfigDto) -> Unit,
    onAddIndicatorAlarm: (MobileAlarmIndicatorKind) -> Unit,
    onBack: () -> Unit,
    onDone: () -> Unit,
) {
    val itemTitle = INDICATOR_CATALOG.firstOrNull { it.id == id }?.name ?: "Settings"
    val alarmKind = when (id) {
        "ema" -> MobileAlarmIndicatorKind.EMA_PRICE
        "vrvp" -> MobileAlarmIndicatorKind.VRVP
        "vmc" -> MobileAlarmIndicatorKind.VMC_SIGNAL
        "rsi" -> MobileAlarmIndicatorKind.RSI
        "supertrend" -> MobileAlarmIndicatorKind.SUPERTREND
        else -> null
    }
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(
            modifier = Modifier
                .size(38.dp)
                .clip(RoundedCornerShape(7.dp))
                .clickable(onClick = onBack),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = Icons.AutoMirrored.Outlined.ArrowBack,
                contentDescription = "Back",
                tint = palette.textMuted,
                modifier = Modifier.size(24.dp),
            )
        }
        Text(
            text = itemTitle,
            color = palette.text,
            fontSize = 17.sp,
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier.weight(1f),
        )
        if (alarmKind != null) {
            SmallPillChip("+ Alarm", true, palette) { onAddIndicatorAlarm(alarmKind) }
        }
        Box(
            modifier = Modifier
                .size(38.dp)
                .clip(RoundedCornerShape(7.dp))
                .clickable(onClick = onDone),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = Icons.Outlined.Close,
                contentDescription = "Close",
                tint = palette.textMuted,
                modifier = Modifier.size(24.dp),
            )
        }
    }
    HorizontalDivider(color = palette.border)

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        when (id) {
            "vrvp" -> {
                val v = config.vrvp
                SettingSwitch("Enabled", v.enabled, palette) { onChange(config.copy(vrvp = v.copy(enabled = it))) }
                InspectorSectionLabel("Rows Layout", palette)
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    listOf("number-of-rows" to "Number of Rows", "ticks-per-row" to "Ticks Per Row").forEach { (k, lbl) ->
                        SmallPillChip(lbl, v.rowsLayout == k, palette) {
                            onChange(config.copy(vrvp = v.copy(rowsLayout = k)))
                        }
                    }
                }
                if (v.rowsLayout == "ticks-per-row") {
                    InspectorSectionLabel("Ticks Per Row (${v.ticksPerRow})", palette)
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        listOf(1, 5, 10, 25, 50, 100).forEach { tk ->
                            SmallPillChip("$tk", v.ticksPerRow == tk, palette) {
                                onChange(config.copy(vrvp = v.copy(ticksPerRow = tk)))
                            }
                        }
                    }
                    IntStepperRow("Ticks Per Row", v.ticksPerRow, 1, 1000, 5, palette) {
                        onChange(config.copy(vrvp = v.copy(ticksPerRow = it)))
                    }
                } else {
                    InspectorSectionLabel("Row Size (${v.rowCount})", palette)
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        listOf(24, 48, 100, 240).forEach { r ->
                            SmallPillChip("$r", v.rowCount == r, palette) {
                                onChange(config.copy(vrvp = v.copy(rowCount = r)))
                            }
                        }
                    }
                    IntStepperRow("Fine Rows", v.rowCount, 8, 400, 4, palette) {
                        onChange(config.copy(vrvp = v.copy(rowCount = it)))
                    }
                }
                IntStepperRow("Value Area %", v.valueAreaPct.toInt(), 50, 95, 5, palette) {
                    onChange(config.copy(vrvp = v.copy(valueAreaPct = it.toDouble())))
                }
                IntStepperRow("Width %", v.widthPct.toInt(), 12, 45, 2, palette) {
                    onChange(config.copy(vrvp = v.copy(widthPct = it.toFloat())))
                }
                InspectorSectionLabel("Display Mode", palette)
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    listOf("up-down" to "Up/Down", "total" to "Total", "delta" to "Delta").forEach { (k, lbl) ->
                        SmallPillChip(lbl, v.mode == k, palette) { onChange(config.copy(vrvp = v.copy(mode = k))) }
                    }
                }
                InspectorSectionLabel("Volume Source", palette)
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    listOf("auto" to "Auto", "global" to "Global", "native" to "Native").forEach { (k, lbl) ->
                        SmallPillChip(lbl, v.volumeSource == k, palette) { onChange(config.copy(vrvp = v.copy(volumeSource = k))) }
                    }
                }
                SettingSwitch("Right Side Anchor", v.rightSide, palette) { onChange(config.copy(vrvp = v.copy(rightSide = it))) }
                SettingSwitch("Show POC Line", v.showPoc, palette) { onChange(config.copy(vrvp = v.copy(showPoc = it))) }
                SettingSwitch("Show VAH / VAL Lines", v.showValueAreaLines, palette) {
                    onChange(config.copy(vrvp = v.copy(showValueAreaLines = it)))
                }
            }
            "ema" -> {
                config.emas.forEachIndexed { idx, ema ->
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(palette.surfaceAlt)
                            .border(0.75.dp, palette.border, RoundedCornerShape(10.dp))
                            .padding(12.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(
                                text = "EMA ${ema.period}",
                                color = resolvedSeriesLabelColor(ema.color, palette),
                                fontWeight = FontWeight.Bold,
                                style = TNUM_STYLE,
                                fontSize = 15.sp,
                                modifier = Modifier.weight(1f),
                            )
                            SmallPillChip(if (ema.visible) "Shown" else "Hidden", ema.visible, palette) {
                                val next = config.emas.toMutableList()
                                next[idx] = ema.copy(visible = !ema.visible)
                                onChange(config.copy(emas = next))
                            }
                            if (config.emas.size > 1) {
                                Spacer(Modifier.width(6.dp))
                                SmallPillChip("✕", false, palette) {
                                    onChange(config.copy(emas = config.emas.filterIndexed { i, _ -> i != idx }))
                                }
                            }
                        }
                        IntStepperRow("Period", ema.period, 2, 500, 1, palette) { p ->
                            val next = config.emas.toMutableList()
                            next[idx] = ema.copy(period = p)
                            onChange(config.copy(emas = next))
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            listOf(9, 21, 50, 100, 200).forEach { preset ->
                                SmallPillChip("$preset", ema.period == preset, palette) {
                                    val next = config.emas.toMutableList()
                                    next[idx] = ema.copy(period = preset)
                                    onChange(config.copy(emas = next))
                                }
                            }
                        }
                        ColorSwatchesRow(ema.color, palette) { hex ->
                            val next = config.emas.toMutableList()
                            next[idx] = ema.copy(color = hex)
                            onChange(config.copy(emas = next))
                        }
                    }
                }
                SmallPillChip("+ Add EMA", true, palette) {
                    val nextPeriod = when (config.emas.size) {
                        0 -> 21
                        1 -> 50
                        2 -> 21
                        else -> 100
                    }
                    onChange(
                        config.copy(
                            emas = config.emas + EmaConfigDto(
                                id = "ema-${System.currentTimeMillis()}",
                                period = nextPeriod,
                                color = "#26A69A",
                                lineWidth = 2.0f,
                                visible = true,
                            ),
                        ),
                    )
                }
            }
            "sma" -> {
                config.smas.forEachIndexed { idx, sma ->
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(palette.surfaceAlt)
                            .border(0.75.dp, palette.border, RoundedCornerShape(10.dp))
                            .padding(12.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(
                                text = "SMA ${sma.period}",
                                color = resolvedSeriesLabelColor(sma.color, palette),
                                fontWeight = FontWeight.Bold,
                                style = TNUM_STYLE,
                                fontSize = 15.sp,
                                modifier = Modifier.weight(1f),
                            )
                            SmallPillChip(if (sma.visible) "Shown" else "Hidden", sma.visible, palette) {
                                val next = config.smas.toMutableList()
                                next[idx] = sma.copy(visible = !sma.visible)
                                onChange(config.copy(smas = next))
                            }
                            Spacer(Modifier.width(6.dp))
                            SmallPillChip("✕", false, palette) {
                                onChange(config.copy(smas = config.smas.filterIndexed { i, _ -> i != idx }))
                            }
                        }
                        IntStepperRow("Period", sma.period, 2, 500, 1, palette) { p ->
                            val next = config.smas.toMutableList()
                            next[idx] = sma.copy(period = p)
                            onChange(config.copy(smas = next))
                        }
                        ColorSwatchesRow(sma.color, palette) { hex ->
                            val next = config.smas.toMutableList()
                            next[idx] = sma.copy(color = hex)
                            onChange(config.copy(smas = next))
                        }
                    }
                }
                SmallPillChip("+ Add SMA", true, palette) {
                    onChange(
                        config.copy(
                            smas = config.smas + SmaConfigDto(
                                id = "sma-${System.currentTimeMillis()}",
                                period = 20,
                                color = "#F59E0B",
                                lineWidth = 1.8f,
                                visible = true,
                            ),
                        ),
                    )
                }
            }
            "bollinger" -> {
                val b = config.bollinger
                SettingSwitch("Enabled", b.enabled, palette) { onChange(config.copy(bollinger = b.copy(enabled = it))) }
                IntStepperRow("Period", b.period, 2, 200, 1, palette) { onChange(config.copy(bollinger = b.copy(period = it))) }
                DoubleStepperRow("StdDev Mult", b.mult, 0.5, 5.0, 0.25, palette) { onChange(config.copy(bollinger = b.copy(mult = it))) }
                ColorSwatchesRow(b.color, palette) { onChange(config.copy(bollinger = b.copy(color = it))) }
            }
            "vwap" -> {
                val v = config.vwap
                SettingSwitch("Enabled", v.enabled, palette) { onChange(config.copy(vwap = v.copy(enabled = it))) }
                SettingSwitch("Show ±1σ / ±2σ Bands", v.showBands, palette) { onChange(config.copy(vwap = v.copy(showBands = it))) }
                ColorSwatchesRow(v.color, palette) { onChange(config.copy(vwap = v.copy(color = it))) }
            }
            "supertrend" -> {
                val s = config.supertrend
                SettingSwitch("Enabled", s.enabled, palette) { onChange(config.copy(supertrend = s.copy(enabled = it))) }
                IntStepperRow("ATR Period", s.atrPeriod, 2, 100, 1, palette) { onChange(config.copy(supertrend = s.copy(atrPeriod = it))) }
                DoubleStepperRow("Factor", s.factor, 0.5, 10.0, 0.25, palette) { onChange(config.copy(supertrend = s.copy(factor = it))) }
            }
            "ichimoku" -> {
                val ic = config.ichimoku
                SettingSwitch("Enabled", ic.enabled, palette) { onChange(config.copy(ichimoku = ic.copy(enabled = it))) }
                IntStepperRow("Conversion (Tenkan)", ic.conversionLen, 2, 100, 1, palette) { onChange(config.copy(ichimoku = ic.copy(conversionLen = it))) }
                IntStepperRow("Base (Kijun)", ic.baseLen, 2, 150, 1, palette) { onChange(config.copy(ichimoku = ic.copy(baseLen = it))) }
                IntStepperRow("Span B Length", ic.spanBLen, 2, 250, 1, palette) { onChange(config.copy(ichimoku = ic.copy(spanBLen = it))) }
                IntStepperRow("Displacement", ic.displacement, 1, 100, 1, palette) { onChange(config.copy(ichimoku = ic.copy(displacement = it))) }
            }
            "psar" -> {
                val p = config.psar
                SettingSwitch("Enabled", p.enabled, palette) { onChange(config.copy(psar = p.copy(enabled = it))) }
                DoubleStepperRow("Start", p.start, 0.005, 0.1, 0.005, palette) { onChange(config.copy(psar = p.copy(start = it))) }
                DoubleStepperRow("Increment", p.increment, 0.005, 0.1, 0.005, palette) { onChange(config.copy(psar = p.copy(increment = it))) }
                DoubleStepperRow("Maximum", p.maximum, 0.05, 0.6, 0.05, palette) { onChange(config.copy(psar = p.copy(maximum = it))) }
            }
            "keltner" -> {
                val k = config.keltner
                SettingSwitch("Enabled", k.enabled, palette) { onChange(config.copy(keltner = k.copy(enabled = it))) }
                IntStepperRow("EMA Length", k.emaPeriod, 2, 200, 1, palette) { onChange(config.copy(keltner = k.copy(emaPeriod = it))) }
                IntStepperRow("ATR Length", k.atrPeriod, 2, 100, 1, palette) { onChange(config.copy(keltner = k.copy(atrPeriod = it))) }
                DoubleStepperRow("Multiplier", k.mult, 0.5, 5.0, 0.25, palette) { onChange(config.copy(keltner = k.copy(mult = it))) }
            }
            "vmc" -> {
                val m = config.vmc
                SettingSwitch("Enabled", m.enabled, palette) { onChange(config.copy(vmc = m.copy(enabled = it))) }
                IntStepperRow("WT Channel Len", m.wtChannelLen, 2, 50, 1, palette) { onChange(config.copy(vmc = m.copy(wtChannelLen = it))) }
                IntStepperRow("WT Average Len", m.wtAverageLen, 2, 50, 1, palette) { onChange(config.copy(vmc = m.copy(wtAverageLen = it))) }
                IntStepperRow("WT MA Len", m.wtMaLen, 1, 20, 1, palette) { onChange(config.copy(vmc = m.copy(wtMaLen = it))) }
                SettingSwitch("Show WT Divergences", m.showWtDivs, palette) { onChange(config.copy(vmc = m.copy(showWtDivs = it))) }
                SettingSwitch("Show RSI Divergences", m.showRsiDivs, palette) { onChange(config.copy(vmc = m.copy(showRsiDivs = it))) }
                SettingSwitch("Show Gold Buy Signals", m.showGoldBuy, palette) { onChange(config.copy(vmc = m.copy(showGoldBuy = it))) }
            }
            "rsi" -> {
                val r = config.rsiPane
                SettingSwitch("Enabled", r.enabled, palette) { onChange(config.copy(rsiPane = r.copy(enabled = it))) }
                IntStepperRow("RSI Period", r.period, 2, 100, 1, palette) { onChange(config.copy(rsiPane = r.copy(period = it))) }
                IntStepperRow("Signal MA", r.maPeriod, 1, 100, 1, palette) { onChange(config.copy(rsiPane = r.copy(maPeriod = it))) }
            }
            "macd" -> {
                val m = config.macd
                SettingSwitch("Enabled", m.enabled, palette) { onChange(config.copy(macd = m.copy(enabled = it))) }
                IntStepperRow("Fast Length", m.fastLen, 2, 100, 1, palette) { onChange(config.copy(macd = m.copy(fastLen = it))) }
                IntStepperRow("Slow Length", m.slowLen, 3, 200, 1, palette) { onChange(config.copy(macd = m.copy(slowLen = it))) }
                IntStepperRow("Signal Length", m.signalLen, 1, 50, 1, palette) { onChange(config.copy(macd = m.copy(signalLen = it))) }
            }
            "stochrsi" -> {
                val s = config.stochRsiPane
                SettingSwitch("Enabled", s.enabled, palette) { onChange(config.copy(stochRsiPane = s.copy(enabled = it))) }
                IntStepperRow("RSI Length", s.rsiLen, 2, 100, 1, palette) { onChange(config.copy(stochRsiPane = s.copy(rsiLen = it))) }
                IntStepperRow("Stoch Length", s.stochLen, 2, 100, 1, palette) { onChange(config.copy(stochRsiPane = s.copy(stochLen = it))) }
                IntStepperRow("Smooth K", s.smoothK, 1, 20, 1, palette) { onChange(config.copy(stochRsiPane = s.copy(smoothK = it))) }
                IntStepperRow("Smooth D", s.smoothD, 1, 20, 1, palette) { onChange(config.copy(stochRsiPane = s.copy(smoothD = it))) }
            }
            "squeeze" -> {
                val sq = config.squeeze
                SettingSwitch("Enabled", sq.enabled, palette) { onChange(config.copy(squeeze = sq.copy(enabled = it))) }
                IntStepperRow("BB Length", sq.bbLen, 2, 100, 1, palette) { onChange(config.copy(squeeze = sq.copy(bbLen = it))) }
                DoubleStepperRow("BB Mult", sq.bbMult, 0.5, 4.0, 0.25, palette) { onChange(config.copy(squeeze = sq.copy(bbMult = it))) }
                IntStepperRow("KC Length", sq.kcLen, 2, 100, 1, palette) { onChange(config.copy(squeeze = sq.copy(kcLen = it))) }
                DoubleStepperRow("KC Mult", sq.kcMult, 0.5, 4.0, 0.25, palette) { onChange(config.copy(squeeze = sq.copy(kcMult = it))) }
            }
            "atr" -> {
                val a = config.atr
                SettingSwitch("Enabled", a.enabled, palette) { onChange(config.copy(atr = a.copy(enabled = it))) }
                IntStepperRow("Period", a.period, 2, 100, 1, palette) { onChange(config.copy(atr = a.copy(period = it))) }
            }
            "adx" -> {
                val a = config.adx
                SettingSwitch("Enabled", a.enabled, palette) { onChange(config.copy(adx = a.copy(enabled = it))) }
                IntStepperRow("DI Period", a.period, 2, 100, 1, palette) { onChange(config.copy(adx = a.copy(period = it))) }
                IntStepperRow("ADX Smoothing", a.smoothing, 2, 100, 1, palette) { onChange(config.copy(adx = a.copy(smoothing = it))) }
            }
            "cvd" -> {
                SettingSwitch("Enabled", config.cvd.enabled, palette) { onChange(config.copy(cvd = config.cvd.copy(enabled = it))) }
            }
            "axis" -> {
                InspectorSectionLabel("Chart Grid Lines", palette)
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    listOf("both" to "Both", "horizontal" to "Horiz", "vertical" to "Vert", "off" to "Off").forEach { (k, lbl) ->
                        SmallPillChip(lbl, config.gridMode == k, palette) {
                            onChange(config.copy(gridMode = k))
                        }
                    }
                }
                if (config.gridMode != "off") {
                    IntStepperRow("Grid Opacity %", (config.gridOpacity * 100f).toInt(), 20, 150, 15, palette) { pct ->
                        onChange(config.copy(gridOpacity = pct / 100f))
                    }
                }
                HorizontalDivider(color = palette.border)
                SettingSwitch("Bottom Volume Bars", config.showVolumeBars, palette) { onChange(config.copy(showVolumeBars = it)) }
                SettingSwitch("Candle Close Countdown Timer", config.showCountdown, palette) { onChange(config.copy(showCountdown = it)) }
                SettingSwitch("Mark Price Horizontal Line", config.showMarkLine, palette) { onChange(config.copy(showMarkLine = it)) }
                SettingSwitch("EMA Axis Labels", config.showEmaAxisLabels, palette) { onChange(config.copy(showEmaAxisLabels = it)) }
            }
        }
    }
}
