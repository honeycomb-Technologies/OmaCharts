package com.omacharts.android

import android.content.Context
import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.FormatListBulleted
import androidx.compose.material.icons.automirrored.outlined.FormatListBulleted
import androidx.compose.material.icons.filled.CandlestickChart
import androidx.compose.material.icons.filled.Menu
import androidx.compose.material.icons.outlined.CandlestickChart
import androidx.compose.material.icons.outlined.Menu
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.view.WindowCompat
import com.omacharts.android.ui.ChartScreen
import com.omacharts.android.ui.MenuScreen
import com.omacharts.android.ui.OmaPalette
import com.omacharts.android.ui.OmaThemePreset
import com.omacharts.android.ui.WatchlistScreen
import com.omacharts.android.ui.paletteFor
import com.omacharts.android.widget.WatchlistRefreshWorker

class MainActivity : ComponentActivity() {

    private var selectedTab by mutableIntStateOf(TAB_CHART)
    private var activeMarketKey by mutableStateOf("strike:NIGHT-USD")
    private var activeTimeframe by mutableStateOf("15m")
    private var incomingPairUri by mutableStateOf<String?>(null)
    private var themePreset by mutableStateOf(OmaThemePreset.LAVENDER_PLUM)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val prefs = getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        themePreset = OmaThemePreset.fromKey(prefs.getString(KEY_THEME_PRESET, null))
        prefs.getString(KEY_ACTIVE_MARKET, null)?.takeIf { it.isNotBlank() }?.let {
            activeMarketKey = it
        }
        prefs.getString(KEY_ACTIVE_TIMEFRAME, null)?.takeIf { it.isNotBlank() }?.let {
            activeTimeframe = it
        }
        selectedTab = prefs.getInt(KEY_SELECTED_TAB, TAB_CHART).coerceIn(TAB_WATCHLIST, TAB_MENU)
        handleIncomingIntent(intent)

        setContent {
            val palette = paletteFor(themePreset)

            SideEffect {
                @Suppress("DEPRECATION")
                window.statusBarColor = palette.surface.toArgb()
                @Suppress("DEPRECATION")
                window.navigationBarColor = palette.surface.toArgb()
                val controller = WindowCompat.getInsetsController(window, window.decorView)
                controller.isAppearanceLightStatusBars = palette.isLight
                controller.isAppearanceLightNavigationBars = palette.isLight
            }

            fun selectTheme(next: OmaThemePreset) {
                themePreset = next
                prefs.edit().putString(KEY_THEME_PRESET, next.key).apply()
            }

            fun selectMarket(key: String) {
                if (key.isBlank()) return
                activeMarketKey = key
                prefs.edit().putString(KEY_ACTIVE_MARKET, key).apply()
            }

            fun selectTimeframe(tf: String) {
                if (tf.isBlank()) return
                activeTimeframe = tf
                prefs.edit().putString(KEY_ACTIVE_TIMEFRAME, tf).apply()
            }

            fun selectTab(tab: Int) {
                val clamped = tab.coerceIn(TAB_WATCHLIST, TAB_MENU)
                selectedTab = clamped
                prefs.edit().putInt(KEY_SELECTED_TAB, clamped).apply()
            }

            Scaffold(
                containerColor = palette.bg,
                bottomBar = {
                    SleekBottomTabBar(
                        selectedTab = selectedTab,
                        palette = palette,
                        onSelect = { selectTab(it) },
                    )
                },
            ) { innerPadding ->
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(innerPadding),
                ) {
                    when (selectedTab) {
                        TAB_WATCHLIST -> WatchlistScreen(
                            palette = palette,
                            onOpenChart = { key ->
                                selectMarket(key)
                                selectTab(TAB_CHART)
                            },
                        )
                        TAB_CHART -> ChartScreen(
                            marketKey = activeMarketKey,
                            timeframe = activeTimeframe,
                            palette = palette,
                            onTimeframeChange = { selectTimeframe(it) },
                            onOpenSymbolPicker = { selectTab(TAB_WATCHLIST) },
                        )
                        TAB_MENU -> MenuScreen(
                            palette = palette,
                            incomingPairUri = incomingPairUri,
                            onSelectTheme = { selectTheme(it) },
                            onOpenMarket = { key ->
                                selectMarket(key)
                                selectTab(TAB_CHART)
                            },
                            onConsumeIncomingPair = { incomingPairUri = null },
                        )
                    }
                }
            }
        }
    }

    override fun onResume() {
        super.onResume()
        WatchlistRefreshWorker.scheduleAutoRefresh(this)
        WatchlistRefreshWorker.triggerImmediate(this)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleIncomingIntent(intent)
    }

    private fun handleIncomingIntent(intent: Intent?) {
        if (intent == null) return
        val prefs = getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val dataUri = intent.data?.toString()
        if (!dataUri.isNullOrBlank() && dataUri.startsWith("omacharts://pair")) {
            incomingPairUri = dataUri
            selectedTab = TAB_MENU
            return
        }
        intent.getStringExtra(EXTRA_MARKET_KEY)?.let { key ->
            if (key.isNotBlank()) {
                activeMarketKey = key
                prefs.edit().putString(KEY_ACTIVE_MARKET, key).apply()
            }
        }
        if (intent.hasExtra(EXTRA_OPEN_TAB)) {
            val tab = intent.getIntExtra(EXTRA_OPEN_TAB, TAB_CHART).coerceIn(TAB_WATCHLIST, TAB_MENU)
            selectedTab = tab
            prefs.edit().putInt(KEY_SELECTED_TAB, tab).apply()
        }
    }

    companion object {
        private const val PREFS_NAME = "omacharts_prefs"
        private const val KEY_THEME_PRESET = "theme_preset"
        private const val KEY_ACTIVE_MARKET = "active_market_key"
        private const val KEY_ACTIVE_TIMEFRAME = "active_timeframe"
        private const val KEY_SELECTED_TAB = "selected_tab"
        const val EXTRA_MARKET_KEY = "extra_market_key"
        const val EXTRA_OPEN_TAB = "extra_open_tab"
        const val TAB_WATCHLIST = 0
        const val TAB_CHART = 1
        const val TAB_MENU = 2
    }
}

@Composable
private fun SleekBottomTabBar(
    selectedTab: Int,
    palette: OmaPalette,
    onSelect: (Int) -> Unit,
) {
    val haptic = LocalHapticFeedback.current
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(palette.surface)
            .navigationBarsPadding(),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        HorizontalDivider(color = palette.border, thickness = 0.5.dp)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .widthIn(max = 520.dp)
                .height(62.dp)
                .padding(horizontal = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            SleekTabItem(
                label = "Watchlist",
                icon = if (selectedTab == MainActivity.TAB_WATCHLIST) {
                    Icons.AutoMirrored.Filled.FormatListBulleted
                } else {
                    Icons.AutoMirrored.Outlined.FormatListBulleted
                },
                selected = selectedTab == MainActivity.TAB_WATCHLIST,
                palette = palette,
                modifier = Modifier.weight(1f),
                onClick = {
                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    onSelect(MainActivity.TAB_WATCHLIST)
                },
            )
            SleekTabItem(
                label = "Chart",
                icon = if (selectedTab == MainActivity.TAB_CHART) {
                    Icons.Filled.CandlestickChart
                } else {
                    Icons.Outlined.CandlestickChart
                },
                selected = selectedTab == MainActivity.TAB_CHART,
                palette = palette,
                modifier = Modifier.weight(1f),
                onClick = {
                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    onSelect(MainActivity.TAB_CHART)
                },
            )
            SleekTabItem(
                label = "Menu",
                icon = if (selectedTab == MainActivity.TAB_MENU) {
                    Icons.Filled.Menu
                } else {
                    Icons.Outlined.Menu
                },
                selected = selectedTab == MainActivity.TAB_MENU,
                palette = palette,
                modifier = Modifier.weight(1f),
                onClick = {
                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    onSelect(MainActivity.TAB_MENU)
                },
            )
        }
    }
}

@Composable
private fun SleekTabItem(
    label: String,
    icon: ImageVector,
    selected: Boolean,
    palette: OmaPalette,
    modifier: Modifier,
    onClick: () -> Unit,
) {
    val tint = if (selected) palette.accent else palette.textMuted
    Column(
        modifier = modifier
            .height(62.dp)
            .clip(RoundedCornerShape(12.dp))
            .clickable(onClick = onClick),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Box(
            modifier = Modifier
                .clip(RoundedCornerShape(16.dp))
                .background(if (selected) palette.accentSoft else Color.Transparent)
                .padding(horizontal = 16.dp, vertical = 4.dp),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = icon,
                contentDescription = label,
                tint = tint,
                modifier = Modifier.size(23.dp),
            )
        }
        Spacer(Modifier.height(2.dp))
        Text(
            text = label,
            color = tint,
            fontSize = 11.5.sp,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
        )
    }
}
