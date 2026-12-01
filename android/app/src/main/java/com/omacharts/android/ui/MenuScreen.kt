package com.omacharts.android.ui

import android.content.Context
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowRight
import androidx.compose.material.icons.outlined.DarkMode
import androidx.compose.material.icons.outlined.LightMode
import androidx.compose.material.icons.outlined.Memory
import androidx.compose.material.icons.outlined.NotificationsActive
import androidx.compose.material.icons.outlined.QrCodeScanner
import androidx.compose.material.icons.outlined.Sync
import androidx.compose.material.icons.outlined.Widgets
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.BuildConfig
import com.omacharts.android.data.formatClockTime
import com.omacharts.android.nativebridge.OmaCoreBridge
import com.omacharts.android.widget.OmaWatchlistWidget
import com.omacharts.android.widget.WatchlistRefreshWorker
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private enum class MenuSubScreen {
    ROOT,
    DESKTOP_SYNC,
    ALARMS,
}

@Composable
fun MenuScreen(
    palette: OmaPalette,
    incomingPairUri: String?,
    onCycleTheme: () -> Unit,
    onOpenMarket: (String) -> Unit,
    onConsumeIncomingPair: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val syncPrefs = remember { context.getSharedPreferences(SYNC_PREFS_NAME, Context.MODE_PRIVATE) }

    var subScreen by remember {
        mutableStateOf(if (!incomingPairUri.isNullOrBlank()) MenuSubScreen.DESKTOP_SYNC else MenuSubScreen.ROOT)
    }
    var pairedUri by remember { mutableStateOf(syncPrefs.getString(KEY_PAIRED_URI, "") ?: "") }
    var pairedDevice by remember { mutableStateOf(syncPrefs.getString(KEY_PAIRED_DEVICE, "") ?: "") }
    var lastSyncSec by remember { mutableLongStateOf(syncPrefs.getLong(KEY_LAST_SYNC_SEC, 0L)) }
    var quickSyncing by remember { mutableStateOf(false) }
    var widgetRefreshNote by remember { mutableStateOf("Auto-updates on unlock & every 3m") }
    var armedAlarmCount by remember { mutableStateOf(0) }
    var totalLogCount by remember { mutableStateOf(0) }
    var engineLoaded by remember { mutableStateOf(OmaCoreBridge.nativeLoaded) }

    fun refreshSyncMeta() {
        pairedUri = syncPrefs.getString(KEY_PAIRED_URI, "") ?: ""
        pairedDevice = syncPrefs.getString(KEY_PAIRED_DEVICE, "") ?: ""
        lastSyncSec = syncPrefs.getLong(KEY_LAST_SYNC_SEC, 0L)
    }

    LaunchedEffect(subScreen) {
        if (subScreen == MenuSubScreen.ROOT) {
            engineLoaded = withContext(Dispatchers.IO) { OmaCoreBridge.ensureLoaded() }
            val st = OmaCoreBridge.fetchAlertsState(context)
            armedAlarmCount = st.alerts.count { it.isArmed() }
            totalLogCount = st.logs.size
        }
    }

    LaunchedEffect(incomingPairUri) {
        if (!incomingPairUri.isNullOrBlank()) {
            subScreen = MenuSubScreen.DESKTOP_SYNC
        }
    }

    BackHandler(enabled = subScreen != MenuSubScreen.ROOT) {
        if (subScreen == MenuSubScreen.DESKTOP_SYNC) {
            refreshSyncMeta()
            onConsumeIncomingPair()
        }
        subScreen = MenuSubScreen.ROOT
    }

    if (subScreen == MenuSubScreen.ALARMS) {
        AlarmsHubScreen(
            palette = palette,
            onBack = { subScreen = MenuSubScreen.ROOT },
            onOpenMarket = onOpenMarket,
        )
        return
    }

    if (subScreen == MenuSubScreen.DESKTOP_SYNC) {
        SyncScreen(
            palette = palette,
            incomingPairUri = incomingPairUri,
            onBack = {
                refreshSyncMeta()
                onConsumeIncomingPair()
                subScreen = MenuSubScreen.ROOT
            },
            onSynced = {
                refreshSyncMeta()
                onConsumeIncomingPair()
            },
        )
        return
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.bg),
    ) {
        // Flat pro top header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(palette.surface)
                .padding(horizontal = 16.dp, vertical = 15.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "Menu",
                color = palette.text,
                fontSize = 21.sp,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.weight(1f),
            )
            Text(
                text = "OmaCharts v${BuildConfig.VERSION_NAME}",
                color = palette.textMuted,
                fontFamily = FontFamily.Monospace,
                fontSize = 13.sp,
            )
        }
        HorizontalDivider(color = palette.border, thickness = 0.5.dp)

        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(vertical = 8.dp),
        ) {
            MenuSectionLabel("SYNC & ALARMS", palette)

            val alarmSub = when {
                armedAlarmCount > 0 -> "$armedAlarmCount armed · $totalLogCount triggered"
                totalLogCount > 0 -> "0 armed · $totalLogCount in history"
                else -> "Price, drawing lines & indicator alarms"
            }
            MenuRow(
                icon = Icons.Outlined.NotificationsActive,
                title = "Alarms",
                subtitle = alarmSub,
                palette = palette,
                showChevron = true,
                onClick = { subScreen = MenuSubScreen.ALARMS },
            )
            HorizontalDivider(
                color = palette.border.copy(alpha = 0.55f),
                thickness = 0.5.dp,
                modifier = Modifier.padding(start = 52.dp),
            )

            val syncSubtitle = when {
                quickSyncing -> "Syncing with ${pairedDevice.ifBlank { "Desktop" }}…"
                lastSyncSec > 0L && pairedDevice.isNotBlank() ->
                    "$pairedDevice · Synced ${formatClockTime(lastSyncSec)}"
                else -> "Scan QR code from OmaCharts Desktop"
            }
            MenuRow(
                icon = Icons.Outlined.QrCodeScanner,
                title = "Desktop Sync",
                subtitle = syncSubtitle,
                palette = palette,
                showChevron = true,
                onClick = { subScreen = MenuSubScreen.DESKTOP_SYNC },
            )

            if (pairedUri.isNotBlank()) {
                HorizontalDivider(
                    color = palette.border.copy(alpha = 0.55f),
                    thickness = 0.5.dp,
                    modifier = Modifier.padding(start = 52.dp),
                )
                MenuRow(
                    icon = Icons.Outlined.Sync,
                    title = if (quickSyncing) "Syncing…" else "Sync Now",
                    subtitle = "Pull latest drawings, indicators & watchlist",
                    palette = palette,
                    showChevron = false,
                    onClick = {
                        if (!quickSyncing) {
                            scope.launch {
                                quickSyncing = true
                                val res = OmaCoreBridge.runPairAndSync(context, pairedUri)
                                quickSyncing = false
                                if (res.ok) {
                                    val ts = if (res.serverTime > 0L) res.serverTime else System.currentTimeMillis() / 1000L
                                    lastSyncSec = ts
                                    syncPrefs.edit().putLong(KEY_LAST_SYNC_SEC, ts).apply()
                                    WatchlistRefreshWorker.triggerImmediate(context, force = true)
                                }
                            }
                        }
                    },
                )
            }

            HorizontalDivider(
                color = palette.border.copy(alpha = 0.6f),
                thickness = 0.5.dp,
                modifier = Modifier.padding(vertical = 8.dp),
            )

            MenuSectionLabel("APPEARANCE & WIDGET", palette)

            val themeFullName = when (palette.preset) {
                OmaThemePreset.LAVENDER_PLUM -> "Lavender Plum"
                OmaThemePreset.CLASSIC_DARK -> "Classic Dark"
                OmaThemePreset.CLASSIC_LIGHT -> "Classic Light"
            }
            MenuRow(
                icon = if (palette.isLight) Icons.Outlined.LightMode else Icons.Outlined.DarkMode,
                title = "Theme",
                subtitle = themeFullName,
                palette = palette,
                showChevron = true,
                onClick = onCycleTheme,
            )

            HorizontalDivider(
                color = palette.border.copy(alpha = 0.55f),
                thickness = 0.5.dp,
                modifier = Modifier.padding(start = 52.dp),
            )

            MenuRow(
                icon = Icons.Outlined.Widgets,
                title = "Home Screen Widget",
                subtitle = widgetRefreshNote,
                palette = palette,
                showChevron = false,
                onClick = {
                    OmaWatchlistWidget.pushAll(context)
                    WatchlistRefreshWorker.triggerImmediate(context, force = true)
                    widgetRefreshNote = "Refreshed at ${formatClockTime(System.currentTimeMillis() / 1000L)}"
                },
            )

            HorizontalDivider(
                color = palette.border.copy(alpha = 0.6f),
                thickness = 0.5.dp,
                modifier = Modifier.padding(vertical = 8.dp),
            )

            MenuSectionLabel("SYSTEM", palette)

            MenuRow(
                icon = Icons.Outlined.Memory,
                title = "Chart Engine",
                subtitle = if (engineLoaded) {
                    "Native Rust Core · arm64 · 9 Keyless Feeds"
                } else {
                    "Native Core Unavailable"
                },
                palette = palette,
                showChevron = false,
                onClick = null,
            )

            Spacer(Modifier.height(24.dp))
        }
    }
}

@Composable
private fun MenuSectionLabel(title: String, palette: OmaPalette) {
    Text(
        text = title,
        color = palette.textMuted,
        fontSize = 12.sp,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = 0.8.sp,
        modifier = Modifier.padding(horizontal = 16.dp, vertical = 9.dp),
    )
}

@Composable
private fun MenuRow(
    icon: ImageVector,
    title: String,
    subtitle: String,
    palette: OmaPalette,
    showChevron: Boolean,
    onClick: (() -> Unit)?,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(horizontal = 16.dp, vertical = 15.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = title,
            tint = palette.textMuted,
            modifier = Modifier.size(25.dp),
        )
        Spacer(Modifier.width(16.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                color = palette.text,
                fontSize = 16.5.sp,
                fontWeight = FontWeight.Medium,
            )
            Spacer(Modifier.height(3.dp))
            Text(
                text = subtitle,
                color = palette.textMuted,
                fontSize = 13.5.sp,
            )
        }
        if (showChevron) {
            Icon(
                imageVector = Icons.AutoMirrored.Outlined.KeyboardArrowRight,
                contentDescription = null,
                tint = palette.textMuted.copy(alpha = 0.75f),
                modifier = Modifier.size(22.dp),
            )
        }
    }
}
