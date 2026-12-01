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
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.StarOutline
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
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
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.DRAWING_PALETTE_HEX
import com.omacharts.android.data.EmaConfigDto
import com.omacharts.android.data.IndicatorConfigDto
import com.omacharts.android.data.PriceAlertDto
import com.omacharts.android.data.SmaConfigDto
import com.omacharts.android.data.formatPrice
import com.omacharts.android.data.parseHexColor

private data class IndicatorCatalogItem(
    val id: String,
    val name: String,
    val subtitle: String,
    val category: String,
)

private val INDICATOR_CATALOG = listOf(
    IndicatorCatalogItem("vrvp", "Volume Profile (VRVP)", "Visible-range profile, POC, VAH/VAL", "Overlays"),
    IndicatorCatalogItem("ema", "EMA Ribbon", "Exponential Moving Averages", "Overlays"),
    IndicatorCatalogItem("sma", "SMA Ribbon", "Simple Moving Averages", "Overlays"),
    IndicatorCatalogItem("bollinger", "Bollinger Bands", "Moving average ± std dev bands", "Overlays"),
    IndicatorCatalogItem("vwap", "Session VWAP", "Daily UTC VWAP + ±1σ/±2σ bands", "Overlays"),
    IndicatorCatalogItem("supertrend", "Supertrend", "ATR-based dynamic trend trailing stop", "Overlays"),
    IndicatorCatalogItem("ichimoku", "Ichimoku Cloud", "Tenkan, Kijun, Kumo Cloud, Chikou", "Overlays"),
    IndicatorCatalogItem("psar", "Parabolic SAR", "Stop-and-reverse dot tracker", "Overlays"),
    IndicatorCatalogItem("keltner", "Keltner Channels", "EMA ± ATR volatility envelope", "Overlays"),
    IndicatorCatalogItem("vmc", "VMC Cipher B", "WaveTrend, MFI, RSI, StochRSI & Divergences", "Oscillators"),
    IndicatorCatalogItem("rsi", "RSI (14)", "Relative Strength Index + Signal MA", "Oscillators"),
    IndicatorCatalogItem("macd", "MACD", "Moving Average Convergence Divergence", "Oscillators"),
    IndicatorCatalogItem("stochrsi", "Stoch RSI", "Stochastic oscillator of RSI (K/D)", "Oscillators"),
    IndicatorCatalogItem("squeeze", "Squeeze Momentum", "LazyBear BB-in-KC compression & momentum", "Oscillators"),
    IndicatorCatalogItem("atr", "ATR", "Average True Range volatility", "Oscillators"),
    IndicatorCatalogItem("adx", "ADX / DMI", "Directional Movement & Trend Strength", "Oscillators"),
    IndicatorCatalogItem("cvd", "Cumulative Volume Delta", "Buy vs Sell pressure cumulative flow", "Oscillators"),
    IndicatorCatalogItem("axis", "Chart, Volume & Axis", "Volume histogram, Mark line, Countdown timer", "Volume & Axis"),
)

private fun IndicatorConfigDto.isItemEnabled(id: String): Boolean = when (id) {
    "vrvp" -> vrvp.enabled
    "ema" -> emas.any { it.visible }
    "sma" -> smas.any { it.visible }
    "bollinger" -> bollinger.enabled
    "vwap" -> vwap.enabled
    "supertrend" -> supertrend.enabled
    "ichimoku" -> ichimoku.enabled
    "psar" -> psar.enabled
    "keltner" -> keltner.enabled
    "vmc" -> vmc.enabled
    "rsi" -> rsiPane.enabled
    "macd" -> macd.enabled
    "stochrsi" -> stochRsiPane.enabled
    "squeeze" -> squeeze.enabled
    "atr" -> atr.enabled
    "adx" -> adx.enabled
    "cvd" -> cvd.enabled
    "axis" -> showVolumeBars || showCountdown
    else -> false
}

private fun IndicatorConfigDto.toggleItem(id: String): IndicatorConfigDto = when (id) {
    "vrvp" -> copy(vrvp = vrvp.copy(enabled = !vrvp.enabled))
    "ema" -> {
        val next = !emas.any { it.visible }
        val list = if (emas.isEmpty()) listOf(EmaConfigDto("ema-50", 50, "#EF4444", 2f, "close", true))
        else emas.map { it.copy(visible = next) }
        copy(emas = list)
    }
    "sma" -> {
        val next = !smas.any { it.visible }
        val list = if (smas.isEmpty()) listOf(SmaConfigDto("sma-20", 20, "#F59E0B", 1.8f, "close", true))
        else smas.map { it.copy(visible = next) }
        copy(smas = list)
    }
    "bollinger" -> copy(bollinger = bollinger.copy(enabled = !bollinger.enabled))
    "vwap" -> copy(vwap = vwap.copy(enabled = !vwap.enabled))
    "supertrend" -> copy(supertrend = supertrend.copy(enabled = !supertrend.enabled))
    "ichimoku" -> copy(ichimoku = ichimoku.copy(enabled = !ichimoku.enabled))
    "psar" -> copy(psar = psar.copy(enabled = !psar.enabled))
    "keltner" -> copy(keltner = keltner.copy(enabled = !keltner.enabled))
    "vmc" -> copy(vmc = vmc.copy(enabled = !vmc.enabled))
    "rsi" -> copy(rsiPane = rsiPane.copy(enabled = !rsiPane.enabled))
    "macd" -> copy(macd = macd.copy(enabled = !macd.enabled))
    "stochrsi" -> copy(stochRsiPane = stochRsiPane.copy(enabled = !stochRsiPane.enabled))
    "squeeze" -> copy(squeeze = squeeze.copy(enabled = !squeeze.enabled))
    "atr" -> copy(atr = atr.copy(enabled = !atr.enabled))
    "adx" -> copy(adx = adx.copy(enabled = !adx.enabled))
    "cvd" -> copy(cvd = cvd.copy(enabled = !cvd.enabled))
    "axis" -> copy(showVolumeBars = !showVolumeBars)
    else -> this
}

@Composable
fun FullIndicatorsSheet(
    config: IndicatorConfigDto,
    initialInspectId: String?,
    palette: OmaPalette,
    onChangeConfig: (IndicatorConfigDto) -> Unit,
    onAddIndicatorAlarm: (MobileAlarmIndicatorKind) -> Unit = {},
    onDismiss: () -> Unit,
) {
    var search by remember { mutableStateOf("") }
    var category by remember { mutableStateOf("All") }
    var inspectingId by remember(initialInspectId) { mutableStateOf(initialInspectId) }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.62f))
            .clickable(onClick = onDismiss),
    ) {
        Column(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .heightIn(max = 600.dp)
                .clip(RoundedCornerShape(topStart = 14.dp, topEnd = 14.dp))
                .background(palette.surface)
                .border(1.dp, palette.border, RoundedCornerShape(topStart = 14.dp, topEnd = 14.dp))
                .clickable(enabled = false) {}
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (inspectingId != null) {
                IndicatorInspectorView(
                    id = inspectingId!!,
                    config = config,
                    palette = palette,
                    onChange = onChangeConfig,
                    onAddIndicatorAlarm = onAddIndicatorAlarm,
                    onBack = { inspectingId = null },
                    onDone = onDismiss,
                )
            } else {
                // Header
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Indicators & Settings (18)",
                        color = palette.text,
                        fontSize = 17.5.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.weight(1f),
                    )
                    SmallPillChip("Done", true, palette, onDismiss)
                }

                // Flat search bar
                OutlinedTextField(
                    value = search,
                    onValueChange = { search = it },
                    singleLine = true,
                    placeholder = { Text("Search VRVP, EMA, Ichimoku, VMC, MACD…", color = palette.textMuted, fontSize = 14.sp) },
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedBorderColor = palette.accent,
                        unfocusedBorderColor = palette.border,
                        focusedTextColor = palette.text,
                        unfocusedTextColor = palette.text,
                        focusedContainerColor = palette.surfaceAlt,
                        unfocusedContainerColor = palette.surfaceAlt,
                    ),
                    shape = RoundedCornerShape(8.dp),
                    modifier = Modifier.fillMaxWidth(),
                )

                // Category tabs
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    listOf("All", "Active", "Favorites", "Overlays", "Oscillators", "Volume & Axis").forEach { cat ->
                        SmallPillChip(cat, category == cat, palette) { category = cat }
                    }
                }

                HorizontalDivider(color = palette.border)

                val q = search.trim().lowercase()
                val filtered = INDICATOR_CATALOG.filter { item ->
                    val matchesSearch = q.isEmpty() || item.name.lowercase().contains(q) || item.subtitle.lowercase().contains(q)
                    val matchesCat = when (category) {
                        "All" -> true
                        "Active" -> config.isItemEnabled(item.id)
                        "Favorites" -> config.favoriteIndicators.contains(item.id)
                        else -> item.category == category
                    }
                    matchesSearch && matchesCat
                }

                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f, fill = false)
                        .verticalScroll(rememberScrollState()),
                ) {
                    filtered.forEach { item ->
                        val active = config.isItemEnabled(item.id)
                        val fav = config.favoriteIndicators.contains(item.id)
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    if (item.id == "axis") inspectingId = "axis"
                                    else onChangeConfig(config.toggleItem(item.id))
                                }
                                .padding(vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(38.dp)
                                    .clip(RoundedCornerShape(7.dp))
                                    .clickable {
                                        val nextFavs = if (fav) config.favoriteIndicators - item.id
                                        else config.favoriteIndicators + item.id
                                        onChangeConfig(config.copy(favoriteIndicators = nextFavs))
                                    },
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = if (fav) Icons.Filled.Star else Icons.Outlined.StarOutline,
                                    contentDescription = "Favorite",
                                    tint = if (fav) palette.accent else palette.textMuted,
                                    modifier = Modifier.size(23.dp),
                                )
                            }
                            Spacer(Modifier.width(6.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = item.name,
                                    color = if (active) palette.accent else palette.text,
                                    fontSize = 15.5.sp,
                                    fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                                )
                                Text(
                                    text = item.subtitle,
                                    color = palette.textMuted,
                                    fontSize = 12.5.sp,
                                )
                            }
                            if (item.id != "axis") {
                                Box(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(5.dp))
                                        .background(if (active) palette.accentSoft else Color.Transparent)
                                        .clickable { onChangeConfig(config.toggleItem(item.id)) }
                                        .padding(horizontal = 10.dp, vertical = 6.dp),
                                ) {
                                    Text(
                                        text = if (active) "ON" else "OFF",
                                        color = if (active) palette.accent else palette.textMuted,
                                        fontFamily = FontFamily.Monospace,
                                        fontSize = 12.sp,
                                        fontWeight = FontWeight.SemiBold,
                                    )
                                }
                                Spacer(Modifier.width(4.dp))
                            }
                            Box(
                                modifier = Modifier
                                    .size(38.dp)
                                    .clip(RoundedCornerShape(7.dp))
                                    .clickable { inspectingId = item.id },
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = Icons.Outlined.Settings,
                                    contentDescription = "Settings",
                                    tint = palette.textMuted,
                                    modifier = Modifier.size(23.dp),
                                )
                            }
                        }
                        HorizontalDivider(color = palette.border.copy(alpha = 0.55f))
                    }
                }
            }
        }
    }
}

@Composable
private fun IndicatorInspectorView(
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
                Text("Number of Rows (${v.rowCount})", color = palette.textMuted, fontSize = 11.5.sp, fontFamily = FontFamily.Monospace)
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf(24, 70, 120, 240, 360).forEach { r ->
                        SmallPillChip("$r", v.rowCount == r, palette) {
                            onChange(config.copy(vrvp = v.copy(rowCount = r)))
                        }
                    }
                }
                IntStepperRow("Fine Rows", v.rowCount, 12, 400, 10, palette) {
                    onChange(config.copy(vrvp = v.copy(rowCount = it)))
                }
                IntStepperRow("Value Area %", v.valueAreaPct.toInt(), 50, 95, 5, palette) {
                    onChange(config.copy(vrvp = v.copy(valueAreaPct = it.toDouble())))
                }
                IntStepperRow("Width %", v.widthPct.toInt(), 12, 45, 2, palette) {
                    onChange(config.copy(vrvp = v.copy(widthPct = it.toFloat())))
                }
                Text("Display Mode", color = palette.textMuted, fontSize = 11.5.sp, fontFamily = FontFamily.Monospace)
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("up-down" to "Up/Down", "total" to "Total", "delta" to "Delta").forEach { (k, lbl) ->
                        SmallPillChip(lbl, v.mode == k, palette) { onChange(config.copy(vrvp = v.copy(mode = k))) }
                    }
                }
                Text("Volume Source", color = palette.textMuted, fontSize = 11.5.sp, fontFamily = FontFamily.Monospace)
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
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
                            .clip(RoundedCornerShape(8.dp))
                            .background(palette.surfaceAlt)
                            .border(1.dp, palette.border, RoundedCornerShape(8.dp))
                            .padding(10.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text("EMA ${ema.period}", color = Color(parseHexColor(ema.color)), fontWeight = FontWeight.Bold, modifier = Modifier.weight(1f))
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
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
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
                            .clip(RoundedCornerShape(8.dp))
                            .background(palette.surfaceAlt)
                            .border(1.dp, palette.border, RoundedCornerShape(8.dp))
                            .padding(10.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text("SMA ${sma.period}", color = Color(parseHexColor(sma.color)), fontWeight = FontWeight.Bold, modifier = Modifier.weight(1f))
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
                Text("Chart Grid Lines", color = palette.textMuted, fontSize = 11.5.sp, fontFamily = FontFamily.Monospace)
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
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

@Composable
fun PriceAlertsSheet(
    marketKey: String,
    currentPrice: Double,
    decimals: Int,
    alerts: List<PriceAlertDto>,
    palette: OmaPalette,
    onCreateAlert: (Double, String, String) -> Unit,
    onDeleteAlert: (PriceAlertDto) -> Unit,
    onDismiss: () -> Unit,
) {
    var priceText by remember(currentPrice) { mutableStateOf(formatPrice(currentPrice, decimals).replace(",", "")) }
    var condition by remember { mutableStateOf("cross") }
    var note by remember { mutableStateOf("") }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.62f))
            .clickable(onClick = onDismiss),
    ) {
        Column(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .heightIn(max = 520.dp)
                .clip(RoundedCornerShape(topStart = 14.dp, topEnd = 14.dp))
                .background(palette.surface)
                .border(1.dp, palette.border, RoundedCornerShape(topStart = 14.dp, topEnd = 14.dp))
                .clickable(enabled = false) {}
                .padding(16.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = "Price Alerts · ${marketKey.substringAfter(":")}",
                    color = palette.text,
                    fontSize = 15.5.sp,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.weight(1f),
                )
                SmallPillChip("Done", true, palette, onDismiss)
            }

            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf("cross" to "Crossing", "above" to "Above", "below" to "Below").forEach { (k, lbl) ->
                    SmallPillChip(lbl, condition == k, palette) { condition = k }
                }
            }

            OutlinedTextField(
                value = priceText,
                onValueChange = { priceText = it },
                singleLine = true,
                label = { Text("Target Price", color = palette.textMuted) },
                colors = OutlinedTextFieldDefaults.colors(
                    focusedBorderColor = palette.accent,
                    unfocusedBorderColor = palette.border,
                    focusedTextColor = palette.text,
                    unfocusedTextColor = palette.text,
                ),
                modifier = Modifier.fillMaxWidth(),
            )

            OutlinedTextField(
                value = note,
                onValueChange = { note = it },
                singleLine = true,
                label = { Text("Note (optional)", color = palette.textMuted) },
                colors = OutlinedTextFieldDefaults.colors(
                    focusedBorderColor = palette.accent,
                    unfocusedBorderColor = palette.border,
                    focusedTextColor = palette.text,
                    unfocusedTextColor = palette.text,
                ),
                modifier = Modifier.fillMaxWidth(),
            )

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(8.dp))
                    .background(palette.accent)
                    .clickable {
                        val p = priceText.trim().toDoubleOrNull() ?: return@clickable
                        if (p > 0.0) {
                            onCreateAlert(p, condition, note.trim())
                            note = ""
                        }
                    }
                    .padding(vertical = 11.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = "Create Synced Price Alert",
                    color = if (palette.isLight) Color.White else palette.bg,
                    fontWeight = FontWeight.Bold,
                    fontSize = 13.5.sp,
                )
            }

            if (alerts.isNotEmpty()) {
                HorizontalDivider(color = palette.border)
                Text("Active Alerts (${alerts.size})", color = palette.textMuted, fontSize = 11.5.sp, fontWeight = FontWeight.Bold)
                alerts.forEach { a ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(7.dp))
                            .background(palette.surfaceAlt)
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "${a.condition.uppercase()} ${formatPrice(a.targetPrice, decimals)}",
                                color = Color(0xFFF59E0B),
                                fontFamily = FontFamily.Monospace,
                                fontWeight = FontWeight.Bold,
                                fontSize = 13.sp,
                            )
                            if (a.note.isNotBlank()) {
                                Text(a.note, color = palette.textMuted, fontSize = 11.sp)
                            }
                        }
                        SmallPillChip("Delete", false, palette) { onDeleteAlert(a) }
                    }
                }
            }
        }
    }
}

@Composable
private fun SettingSwitch(label: String, checked: Boolean, palette: OmaPalette, onToggle: (Boolean) -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable { onToggle(!checked) },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = palette.text, fontSize = 15.sp, modifier = Modifier.weight(1f))
        Switch(
            checked = checked,
            onCheckedChange = onToggle,
            colors = SwitchDefaults.colors(
                checkedThumbColor = Color.White,
                checkedTrackColor = palette.accent,
                uncheckedThumbColor = palette.textMuted,
                uncheckedTrackColor = palette.surfaceAlt,
            ),
        )
    }
}

@Composable
private fun IntStepperRow(
    label: String,
    value: Int,
    minV: Int,
    maxV: Int,
    step: Int,
    palette: OmaPalette,
    onChange: (Int) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(label, color = palette.text, fontSize = 14.5.sp, modifier = Modifier.weight(1f))
        SmallPillChip("−", false, palette) { onChange((value - step).coerceIn(minV, maxV)) }
        Text("$value", color = palette.text, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold, fontSize = 15.sp)
        SmallPillChip("+", false, palette) { onChange((value + step).coerceIn(minV, maxV)) }
    }
}

@Composable
private fun DoubleStepperRow(
    label: String,
    value: Double,
    minV: Double,
    maxV: Double,
    step: Double,
    palette: OmaPalette,
    onChange: (Double) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(label, color = palette.text, fontSize = 14.5.sp, modifier = Modifier.weight(1f))
        SmallPillChip("−", false, palette) { onChange((value - step).coerceIn(minV, maxV)) }
        Text("%.2f".format(value), color = palette.text, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold, fontSize = 15.sp)
        SmallPillChip("+", false, palette) { onChange((value + step).coerceIn(minV, maxV)) }
    }
}

@Composable
private fun ColorSwatchesRow(activeHex: String, palette: OmaPalette, onSelect: (String) -> Unit) {
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        DRAWING_PALETTE_HEX.forEach { hex ->
            val sel = activeHex.equals(hex, ignoreCase = true)
            Box(
                modifier = Modifier
                    .size(30.dp)
                    .clip(CircleShape)
                    .background(Color(parseHexColor(hex)))
                    .border(if (sel) 2.5.dp else 1.dp, if (sel) palette.text else palette.border, CircleShape)
                    .clickable { onSelect(hex) },
            )
        }
    }
}
