package com.omacharts.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.DeleteOutline
import androidx.compose.material.icons.outlined.NotificationsActive
import androidx.compose.material.icons.outlined.Pause
import androidx.compose.material.icons.outlined.PlayArrow
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.AlertTriggerLogDto
import com.omacharts.android.data.DrawingDto
import com.omacharts.android.data.IndicatorConfigDto
import com.omacharts.android.data.PriceAlertDto
import com.omacharts.android.data.alertFrequencyLabel
import com.omacharts.android.data.defaultDecimalsForMarket
import com.omacharts.android.data.formatAlertSummary
import com.omacharts.android.data.formatBarTimestamp
import com.omacharts.android.nativebridge.OmaCoreBridge
import kotlinx.coroutines.launch

enum class MobileAlarmTargetTab(val label: String) {
    PRICE("Price"),
    DRAWING("Drawing / Line"),
    INDICATOR("Indicator"),
}

enum class MobileAlarmIndicatorKind(val slug: String, val label: String) {
    EMA_PRICE("ema-price", "Price × EMA"),
    EMA_CROSS("ema-cross", "EMA Cross"),
    VRVP("vrvp", "VRVP Level"),
    VMC_SIGNAL("vmc-signal", "VMC Signal"),
    VMC_OSC("vmc-osc", "VMC Osc"),
    VMC_STOCH("vmc-stoch-cross", "Stoch K/D"),
    RSI("rsi-threshold", "RSI Level"),
    SUPERTREND("supertrend-flip", "Supertrend"),
}

data class AlarmSheetSeed(
    val targetTab: MobileAlarmTargetTab = MobileAlarmTargetTab.PRICE,
    val drawingId: String? = null,
    val indicatorKind: MobileAlarmIndicatorKind = MobileAlarmIndicatorKind.EMA_PRICE,
    val openTab: Int = 0, // 0 = Create, 1 = Alarms, 2 = Log
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AlarmsSheet(
    marketKey: String,
    timeframe: String,
    currentPrice: Double,
    decimals: Int,
    drawings: List<DrawingDto>,
    indicators: IndicatorConfigDto,
    alerts: List<PriceAlertDto>,
    alertLogs: List<AlertTriggerLogDto>,
    seed: AlarmSheetSeed,
    palette: OmaPalette,
    onSaveAlert: (PriceAlertDto) -> Unit,
    onTogglePause: (PriceAlertDto) -> Unit,
    onDeleteAlert: (PriceAlertDto) -> Unit,
    onClearLogs: () -> Unit,
    onDismiss: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var activeTab by remember(seed) { mutableIntStateOf(seed.openTab) }
    val sym = marketKey.substringAfter(":")
    val armedCount = alerts.count { it.isArmed() }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = palette.surface,
        contentColor = palette.text,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(max = 660.dp)
                .padding(horizontal = 16.dp)
                .padding(bottom = 22.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(
                    imageVector = Icons.Outlined.NotificationsActive,
                    contentDescription = null,
                    tint = palette.accent,
                    modifier = Modifier.size(23.dp),
                )
                Text(
                    text = "Alarms · $sym ($timeframe)",
                    color = palette.text,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 17.sp,
                    modifier = Modifier.weight(1f),
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                SmallPillChip("Create", activeTab == 0, palette) { activeTab = 0 }
                SmallPillChip(
                    if (armedCount > 0) "Alarms ($armedCount/${alerts.size})" else "Alarms (${alerts.size})",
                    activeTab == 1,
                    palette,
                ) { activeTab = 1 }
                SmallPillChip("Log (${alertLogs.size})", activeTab == 2, palette) { activeTab = 2 }
            }

            HorizontalDivider(color = palette.border, thickness = 0.5.dp)

            when (activeTab) {
                0 -> AlarmCreatorTab(
                    marketKey = marketKey,
                    timeframe = timeframe,
                    currentPrice = currentPrice,
                    decimals = decimals,
                    drawings = drawings,
                    indicators = indicators,
                    seed = seed,
                    palette = palette,
                    onCreateAlert = { alert ->
                        onSaveAlert(alert)
                        activeTab = 1
                    },
                )
                1 -> AlarmsListSection(
                    alerts = alerts,
                    decimalsOverride = decimals,
                    palette = palette,
                    onTogglePause = onTogglePause,
                    onDeleteAlert = onDeleteAlert,
                    modifier = Modifier.weight(1f, fill = false),
                )
                else -> AlarmLogsSection(
                    logs = alertLogs,
                    palette = palette,
                    onClearLogs = onClearLogs,
                    modifier = Modifier.weight(1f, fill = false),
                )
            }
        }
    }
}

@Composable
fun AlarmsListSection(
    alerts: List<PriceAlertDto>,
    decimalsOverride: Int? = null,
    palette: OmaPalette,
    onTogglePause: (PriceAlertDto) -> Unit,
    onDeleteAlert: (PriceAlertDto) -> Unit,
    onOpenMarket: ((String) -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val amber = Color(0xFFF59E0B)
    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        if (alerts.isEmpty()) {
            Text(
                text = "No alarms set yet. Tap Create or select any line on a chart and tap the bell icon.",
                color = palette.textMuted,
                fontSize = 12.sp,
                modifier = Modifier.padding(vertical = 24.dp),
            )
        } else {
            alerts.forEach { a ->
                val sym = a.marketKey.substringAfter(":")
                val statusCol = when {
                    a.isArmed() -> palette.up
                    a.status == "triggered" -> amber
                    else -> palette.textMuted
                }
                val statusLabel = when {
                    a.isArmed() -> "ARMED"
                    a.status == "triggered" -> "FIRED"
                    else -> "PAUSED"
                }
                val dec = decimalsOverride ?: defaultDecimalsForMarket(a.marketKey)
                val summary = formatAlertSummary(a, dec)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(8.dp))
                        .background(palette.bg)
                        .border(0.5.dp, palette.border, RoundedCornerShape(8.dp))
                        .clickable(enabled = onOpenMarket != null) { onOpenMarket?.invoke(a.marketKey) }
                        .padding(horizontal = 10.dp, vertical = 9.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Box(Modifier.size(8.dp).clip(CircleShape).background(statusCol))
                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = "$sym · ${a.timeframe}",
                                color = palette.text,
                                fontFamily = FontFamily.Monospace,
                                fontWeight = FontWeight.SemiBold,
                                fontSize = 13.5.sp,
                            )
                            Text(
                                text = statusLabel,
                                color = statusCol,
                                fontFamily = FontFamily.Monospace,
                                fontWeight = FontWeight.Bold,
                                fontSize = 11.sp,
                            )
                            Text(
                                text = alertFrequencyLabel(a.frequency),
                                color = palette.textMuted,
                                fontSize = 11.5.sp,
                            )
                        }
                        Text(
                            text = if (a.name.isNotBlank()) "${a.name} — $summary" else summary,
                            color = palette.textMuted,
                            fontSize = 13.sp,
                        )
                    }
                    Box(
                        modifier = Modifier
                            .size(38.dp)
                            .clip(RoundedCornerShape(7.dp))
                            .clickable { onTogglePause(a) },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = if (a.isArmed()) Icons.Outlined.Pause else Icons.Outlined.PlayArrow,
                            contentDescription = if (a.isArmed()) "Pause" else "Resume",
                            tint = if (a.isArmed()) palette.textMuted else palette.up,
                            modifier = Modifier.size(24.dp),
                        )
                    }
                    Box(
                        modifier = Modifier
                            .size(38.dp)
                            .clip(RoundedCornerShape(7.dp))
                            .clickable { onDeleteAlert(a) },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.DeleteOutline,
                            contentDescription = "Delete",
                            tint = palette.down,
                            modifier = Modifier.size(23.dp),
                        )
                    }
                }
            }
        }
    }
}

@Composable
fun AlarmLogsSection(
    logs: List<AlertTriggerLogDto>,
    palette: OmaPalette,
    onClearLogs: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val amber = Color(0xFFF59E0B)
    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        if (logs.isEmpty()) {
            Text(
                text = "No triggered alarms recorded yet.",
                color = palette.textMuted,
                fontSize = 12.sp,
                modifier = Modifier.padding(vertical = 24.dp),
            )
        } else {
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                SmallPillChip("Clear Log", false, palette, onClearLogs)
            }
            logs.forEach { lg ->
                val sym = lg.marketKey.substringAfter(":")
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(8.dp))
                        .background(palette.bg)
                        .border(0.5.dp, palette.border, RoundedCornerShape(8.dp))
                        .padding(horizontal = 10.dp, vertical = 8.dp),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "$sym (${lg.timeframe}) · ${lg.alertName}",
                            color = amber,
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 11.5.sp,
                        )
                        Text(
                            text = formatBarTimestamp(lg.triggeredAt),
                            color = palette.textMuted,
                            fontFamily = FontFamily.Monospace,
                            fontSize = 9.5.sp,
                        )
                    }
                    Text(
                        text = lg.message,
                        color = palette.textMuted,
                        fontSize = 11.5.sp,
                    )
                }
            }
        }
    }
}

/** Full-screen Alarms Manager accessible from Menu -> Alarms (manages all markets + trigger log). */
@Composable
fun AlarmsHubScreen(
    palette: OmaPalette,
    onBack: () -> Unit,
    onOpenMarket: (String) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var tab by remember { mutableIntStateOf(0) }
    var alerts by remember { mutableStateOf<List<PriceAlertDto>>(emptyList()) }
    var logs by remember { mutableStateOf<List<AlertTriggerLogDto>>(emptyList()) }

    fun refresh() {
        scope.launch {
            val st = OmaCoreBridge.fetchAlertsState(context)
            alerts = st.alerts
            logs = st.logs
        }
    }

    LaunchedEffect(Unit) { refresh() }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.bg),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(palette.surface)
                .padding(horizontal = 12.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(40.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .clickable(onClick = onBack),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.AutoMirrored.Outlined.ArrowBack,
                    contentDescription = "Back",
                    tint = palette.text,
                    modifier = Modifier.size(25.dp),
                )
            }
            Text(
                text = "Alarms",
                color = palette.text,
                fontSize = 19.sp,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.weight(1f),
            )
            SmallPillChip("Active (${alerts.size})", tab == 0, palette) { tab = 0 }
            SmallPillChip("Log (${logs.size})", tab == 1, palette) { tab = 1 }
        }
        HorizontalDivider(color = palette.border, thickness = 0.5.dp)

        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(14.dp),
        ) {
            if (tab == 0) {
                AlarmsListSection(
                    alerts = alerts,
                    decimalsOverride = null, // Formats each market with its exact decimal precision!
                    palette = palette,
                    onTogglePause = { a ->
                        val nextActive = !a.isArmed()
                        val updated = a.copy(
                            status = if (nextActive) "active" else "paused",
                            enabled = nextActive,
                            triggeredAt = if (nextActive) null else a.triggeredAt,
                            updatedAt = System.currentTimeMillis() / 1000L,
                        )
                        scope.launch {
                            OmaCoreBridge.saveAlert(context, updated)
                            refresh()
                        }
                    },
                    onDeleteAlert = { a ->
                        scope.launch {
                            OmaCoreBridge.removeAlert(context, a.id)
                            refresh()
                        }
                    },
                    onOpenMarket = onOpenMarket,
                )
            } else {
                AlarmLogsSection(
                    logs = logs,
                    palette = palette,
                    onClearLogs = {
                        scope.launch {
                            OmaCoreBridge.clearAllAlertLogs(context)
                            refresh()
                        }
                    },
                )
            }
        }
    }
}
