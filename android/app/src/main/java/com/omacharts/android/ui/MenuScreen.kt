package com.omacharts.android.ui

import android.content.Context
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowRight
import androidx.compose.material.icons.outlined.Memory
import androidx.compose.material.icons.outlined.NotificationsActive
import androidx.compose.material.icons.outlined.Palette
import androidx.compose.material.icons.outlined.QrCodeScanner
import androidx.compose.material.icons.outlined.Refresh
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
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
    onSelectTheme: (OmaThemePreset) -> Unit,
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
        // Unified pro top header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(palette.surface)
                .padding(horizontal = 16.dp, vertical = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "Settings",
                color = palette.text,
                fontSize = 20.sp,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.weight(1f),
            )
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(6.dp))
                    .background(palette.surfaceAlt)
                    .border(0.5.dp, palette.border, RoundedCornerShape(6.dp))
                    .padding(horizontal = 8.dp, vertical = 4.dp),
            ) {
                Text(
                    text = "v${BuildConfig.VERSION_NAME}",
                    color = palette.textMuted,
                    style = TNUM_STYLE,
                    fontWeight = FontWeight.Medium,
                    fontSize = 12.sp,
                )
            }
        }
        HorizontalDivider(color = palette.border, thickness = 0.5.dp)

        Box(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState()),
            contentAlignment = Alignment.TopCenter,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .widthIn(max = 620.dp)
                    .padding(horizontal = 14.dp, vertical = 12.dp),
            ) {
                MenuSectionLabel("SYNC & ALARMS", palette)

                MenuCardGroup(palette) {
                    val alarmSub = when {
                        armedAlarmCount > 0 -> "$armedAlarmCount armed · $totalLogCount triggered"
                        totalLogCount > 0 -> "0 armed · $totalLogCount in history"
                        else -> "Price, drawing lines & indicator alarms"
                    }
                    MenuRow(
                        icon = Icons.Outlined.NotificationsActive,
                        iconTint = if (armedAlarmCount > 0) palette.accent else palette.textMuted,
                        title = "Alarms",
                        subtitle = alarmSub,
                        palette = palette,
                        trailing = {
                            if (armedAlarmCount > 0) {
                                Box(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(palette.accentSoft)
                                        .padding(horizontal = 8.dp, vertical = 3.dp),
                                ) {
                                    Text(
                                        text = "$armedAlarmCount",
                                        color = palette.accent,
                                        style = TNUM_STYLE,
                                        fontWeight = FontWeight.Bold,
                                        fontSize = 12.sp,
                                    )
                                }
                                Spacer(Modifier.width(6.dp))
                            }
                            Icon(
                                imageVector = Icons.AutoMirrored.Outlined.KeyboardArrowRight,
                                contentDescription = null,
                                tint = palette.textMuted,
                                modifier = Modifier.size(20.dp),
                            )
                        },
                        onClick = { subScreen = MenuSubScreen.ALARMS },
                    )

                    MenuInsetDivider(palette)

                    val syncSubtitle = when {
                        quickSyncing -> "Syncing with ${pairedDevice.ifBlank { "Desktop" }}…"
                        lastSyncSec > 0L && pairedDevice.isNotBlank() ->
                            "$pairedDevice · Synced ${formatClockTime(lastSyncSec)}"
                        else -> "Scan QR code from OmaCharts Desktop"
                    }
                    MenuRow(
                        icon = Icons.Outlined.QrCodeScanner,
                        iconTint = if (pairedUri.isNotBlank()) palette.up else palette.textMuted,
                        title = "Desktop Sync",
                        subtitle = syncSubtitle,
                        palette = palette,
                        trailing = {
                            Icon(
                                imageVector = Icons.AutoMirrored.Outlined.KeyboardArrowRight,
                                contentDescription = null,
                                tint = palette.textMuted,
                                modifier = Modifier.size(20.dp),
                            )
                        },
                        onClick = { subScreen = MenuSubScreen.DESKTOP_SYNC },
                    )

                    if (pairedUri.isNotBlank()) {
                        MenuInsetDivider(palette)
                        MenuRow(
                            icon = Icons.Outlined.Sync,
                            iconTint = palette.accent,
                            title = if (quickSyncing) "Syncing…" else "Sync Now",
                            subtitle = "Pull latest drawings, indicators & watchlist",
                            palette = palette,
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
                }

                Spacer(Modifier.height(14.dp))
                MenuSectionLabel("APPEARANCE & WIDGET", palette)

                MenuCardGroup(palette) {
                    // Inline 3-way segmented Theme selector with swatches (instant 1-tap switching!)
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 14.dp, vertical = 13.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            MenuIconBadge(Icons.Outlined.Palette, palette.accent, palette)
                            Spacer(Modifier.width(12.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = "Appearance",
                                    color = palette.text,
                                    fontSize = 15.5.sp,
                                    fontWeight = FontWeight.Medium,
                                )
                                Text(
                                    text = when (palette.preset) {
                                        OmaThemePreset.LAVENDER_PLUM -> "Lavender Plum"
                                        OmaThemePreset.CLASSIC_DARK -> "Classic Dark"
                                        OmaThemePreset.CLASSIC_LIGHT -> "Classic Light"
                                    },
                                    color = palette.textMuted,
                                    fontSize = 12.5.sp,
                                )
                            }
                        }

                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .background(palette.surfaceAlt)
                                .border(0.75.dp, palette.border.copy(alpha = 0.75f), RoundedCornerShape(10.dp))
                                .padding(3.dp),
                            horizontalArrangement = Arrangement.spacedBy(3.dp),
                        ) {
                            listOf(
                                Triple(OmaThemePreset.LAVENDER_PLUM, "Plum", Color(0xFF15101F) to Color(0xFFC084FC)),
                                Triple(OmaThemePreset.CLASSIC_DARK, "Dark", Color(0xFF151519) to Color(0xFFE4E4E7)),
                                Triple(OmaThemePreset.CLASSIC_LIGHT, "Light", Color(0xFFFFFFFF) to Color(0xFF7E22CE)),
                            ).forEach { (preset, label, swatches) ->
                                val selected = palette.preset == preset
                                Row(
                                    modifier = Modifier
                                        .weight(1f)
                                        .height(38.dp)
                                        .clip(RoundedCornerShape(8.dp))
                                        .background(if (selected) palette.surfaceElevated else Color.Transparent)
                                        .then(
                                            if (selected) {
                                                Modifier.border(0.75.dp, palette.accent.copy(alpha = 0.5f), RoundedCornerShape(8.dp))
                                            } else {
                                                Modifier
                                            },
                                        )
                                        .clickable { onSelectTheme(preset) },
                                    horizontalArrangement = Arrangement.Center,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(11.dp)
                                            .clip(CircleShape)
                                            .background(swatches.first)
                                            .border(1.dp, swatches.second, CircleShape),
                                    )
                                    Spacer(Modifier.width(6.dp))
                                    Text(
                                        text = label,
                                        color = if (selected) palette.accent else palette.textMuted,
                                        fontSize = 13.sp,
                                        fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                                    )
                                }
                            }
                        }
                    }

                    MenuInsetDivider(palette)

                    MenuRow(
                        icon = Icons.Outlined.Widgets,
                        iconTint = palette.textMuted,
                        title = "Home Screen Widget",
                        subtitle = widgetRefreshNote,
                        palette = palette,
                        trailing = {
                            Row(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(8.dp))
                                    .background(palette.surfaceAlt)
                                    .border(0.5.dp, palette.border, RoundedCornerShape(8.dp))
                                    .padding(horizontal = 9.dp, vertical = 5.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                Icon(
                                    imageVector = Icons.Outlined.Refresh,
                                    contentDescription = "Refresh widget",
                                    tint = palette.accent,
                                    modifier = Modifier.size(14.dp),
                                )
                                Text(
                                    text = "Refresh",
                                    color = palette.accent,
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.SemiBold,
                                )
                            }
                        },
                        onClick = {
                            OmaWatchlistWidget.pushAll(context)
                            WatchlistRefreshWorker.triggerImmediate(context, force = true)
                            widgetRefreshNote = "Refreshed at ${formatClockTime(System.currentTimeMillis() / 1000L)}"
                        },
                    )
                }

                Spacer(Modifier.height(14.dp))
                MenuSectionLabel("SYSTEM", palette)

                MenuCardGroup(palette) {
                    MenuRow(
                        icon = Icons.Outlined.Memory,
                        iconTint = if (engineLoaded) palette.up else palette.down,
                        title = "Chart Engine",
                        subtitle = if (engineLoaded) {
                            "Native Rust Core · arm64 · 9 Keyless Feeds"
                        } else {
                            "Native Core Unavailable"
                        },
                        palette = palette,
                        trailing = {
                            Box(
                                modifier = Modifier
                                    .size(9.dp)
                                    .clip(CircleShape)
                                    .background(if (engineLoaded) palette.up else palette.down),
                            )
                        },
                        onClick = null,
                    )
                }

                Spacer(Modifier.height(24.dp))
            }
        }
    }
}

@Composable
private fun MenuSectionLabel(title: String, palette: OmaPalette) {
    Text(
        text = title,
        color = palette.textMuted,
        fontSize = 11.5.sp,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = 0.8.sp,
        modifier = Modifier.padding(start = 6.dp, bottom = 7.dp),
    )
}

@Composable
private fun MenuCardGroup(
    palette: OmaPalette,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(palette.surface)
            .border(0.75.dp, palette.border.copy(alpha = 0.85f), RoundedCornerShape(14.dp)),
        content = content,
    )
}

@Composable
private fun MenuInsetDivider(palette: OmaPalette) {
    HorizontalDivider(
        color = palette.border.copy(alpha = 0.55f),
        thickness = 0.5.dp,
        modifier = Modifier.padding(start = 62.dp, end = 14.dp),
    )
}

@Composable
private fun MenuIconBadge(
    icon: ImageVector,
    tint: Color,
    palette: OmaPalette,
) {
    Box(
        modifier = Modifier
            .size(36.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(palette.surfaceAlt),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = tint,
            modifier = Modifier.size(20.dp),
        )
    }
}

@Composable
private fun MenuRow(
    icon: ImageVector,
    iconTint: Color,
    title: String,
    subtitle: String,
    palette: OmaPalette,
    trailing: (@Composable () -> Unit)? = null,
    onClick: (() -> Unit)?,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(horizontal = 14.dp, vertical = 13.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        MenuIconBadge(icon, iconTint, palette)
        Spacer(Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                color = palette.text,
                fontSize = 15.5.sp,
                fontWeight = FontWeight.Medium,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                text = subtitle,
                color = palette.textMuted,
                fontSize = 12.5.sp,
            )
        }
        if (trailing != null) {
            Spacer(Modifier.width(8.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                trailing()
            }
        }
    }
}
