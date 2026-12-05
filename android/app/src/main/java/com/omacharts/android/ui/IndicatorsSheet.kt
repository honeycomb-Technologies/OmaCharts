package com.omacharts.android.ui

import androidx.activity.compose.BackHandler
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
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.StarOutline
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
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
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.EmaConfigDto
import com.omacharts.android.data.IndicatorConfigDto
import com.omacharts.android.data.SmaConfigDto

internal data class IndicatorCatalogItem(
    val id: String,
    val name: String,
    val subtitle: String,
    val category: String,
)

internal val INDICATOR_CATALOG = listOf(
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

    BackHandler {
        if (inspectingId != null && initialInspectId == null) {
            inspectingId = null
        } else {
            onDismiss()
        }
    }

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
                .widthIn(max = 560.dp)
                .heightIn(max = 620.dp)
                .clip(RoundedCornerShape(topStart = 18.dp, topEnd = 18.dp))
                .background(palette.surface)
                .border(0.75.dp, palette.border, RoundedCornerShape(topStart = 18.dp, topEnd = 18.dp))
                .pointerInput(Unit) {}
                .navigationBarsPadding()
                .imePadding()
                .padding(horizontal = 14.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Box(
                modifier = Modifier
                    .align(Alignment.CenterHorizontally)
                    .size(width = 36.dp, height = 4.dp)
                    .clip(CircleShape)
                    .background(palette.border),
            )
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
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Indicators (${INDICATOR_CATALOG.size})",
                        color = palette.text,
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.weight(1f),
                    )
                    SmallPillChip("Done", true, palette, onDismiss)
                }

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
                    if (filtered.isEmpty()) {
                        val emptyCopy = when (category) {
                            "Favorites" -> "No favorite indicators yet. Tap the star beside any indicator to pin it here."
                            "Active" -> "No active indicators on this chart. Switch to All to enable overlays or oscillators."
                            else -> "No indicators match \"$search\"."
                        }
                        Text(
                            text = emptyCopy,
                            color = palette.textMuted,
                            fontSize = 13.5.sp,
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 28.dp),
                        )
                    }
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
                                    tint = if (fav) palette.warning else palette.textMuted,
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
