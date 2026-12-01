package com.omacharts.android.widget

import android.appwidget.AppWidgetManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.longPreferencesKey
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.glance.GlanceId
import androidx.glance.GlanceModifier
import androidx.glance.Image
import androidx.glance.ImageProvider
import androidx.glance.LocalSize
import androidx.glance.action.clickable
import androidx.glance.appwidget.GlanceAppWidget
import androidx.glance.appwidget.GlanceAppWidgetReceiver
import androidx.glance.appwidget.SizeMode
import androidx.glance.appwidget.action.actionStartActivity
import androidx.glance.appwidget.cornerRadius
import androidx.glance.appwidget.lazy.LazyColumn
import androidx.glance.appwidget.lazy.itemsIndexed
import androidx.glance.appwidget.provideContent
import androidx.glance.background
import androidx.glance.currentState
import androidx.glance.layout.Alignment
import androidx.glance.layout.Box
import androidx.glance.layout.Column
import androidx.glance.layout.Row
import androidx.glance.layout.Spacer
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.fillMaxWidth
import androidx.glance.layout.height
import androidx.glance.layout.padding
import androidx.glance.layout.size
import androidx.glance.layout.width
import androidx.glance.state.GlanceStateDefinition
import androidx.glance.state.PreferencesGlanceStateDefinition
import androidx.glance.text.FontWeight
import androidx.glance.text.Text
import androidx.glance.text.TextStyle
import androidx.glance.unit.ColorProvider
import com.omacharts.android.MainActivity
import com.omacharts.android.R
import com.omacharts.android.data.OmaJson
import com.omacharts.android.data.TickerSnapshotDto
import com.omacharts.android.data.formatPrice
import com.omacharts.android.data.formatSignedDelta
import com.omacharts.android.data.formatSignedPct
import com.omacharts.android.data.parseHexColor
import com.omacharts.android.ui.loadWidgetSafeLogoBitmap
import com.omacharts.android.ui.resolveAssetDrawable

/**
 * Sleek, brandless, headerless Home Screen Watchlist Widget:
 * - Zero top bar, zero branding, zero title clutter — pure watchlist rows only
 * - SizeMode.Exact for crisp Galaxy Z Fold Cover <-> Unfolded screen transitions
 * - Binder-IPC-safe 64×64px bounded logos (~16 KB max each, zero TransactionTooLargeException)
 * - Renders a direct Column whenever items fit (zero scrollbar & 100% immune to One UI Home
 *   RemoteCollectionItems blanking after unfold or app swipe-away), upgrading to LazyColumn
 *   with stable itemIds only when the watchlist overflows widget height.
 * - Self-refreshing automatically on screen unlock + every 3 minutes via WatchlistRefreshWorker
 * - Tap any row to jump straight to that exact asset's live chart
 */
class OmaWatchlistWidget : GlanceAppWidget(errorUiLayout = R.layout.widget_watchlist_loading) {

    override val stateDefinition: GlanceStateDefinition<*> = PreferencesGlanceStateDefinition
    override val sizeMode: SizeMode = SizeMode.Exact

    override suspend fun provideGlance(context: Context, id: GlanceId) {
        provideContent {
            val prefs = currentState<Preferences>()
            val shared = context.getSharedPreferences(
                WatchlistRefreshWorker.PREFS_NAME,
                Context.MODE_PRIVATE,
            )
            val rawJson = prefs[TICKERS_JSON_KEY]
                ?: shared.getString(WatchlistRefreshWorker.KEY_TICKERS_JSON, null)

            val tickers = runCatching {
                if (rawJson.isNullOrBlank()) defaultPlaceholderTickers()
                else OmaJson.decodeFromString<List<TickerSnapshotDto>>(rawJson)
                    .take(20)
                    .ifEmpty { defaultPlaceholderTickers() }
            }.getOrElse { defaultPlaceholderTickers() }

            SleekWatchlistContent(context = context, tickers = tickers)
        }
    }

    @Composable
    private fun SleekWatchlistContent(
        context: Context,
        tickers: List<TickerSnapshotDto>,
    ) {
        val cardBg = Color(0xF00D0A13)
        val dividerCol = Color(0xFF211A2E)
        val widgetSize = LocalSize.current
        // Each row is ~54dp tall; prefer direct inline Column when all items fit (eliminates
        // scrollbar overlap AND Samsung One UI Home LazyColumn blanking on Cover <-> Unfold).
        // Capped at <= 8 rows so Glance's 10-child static Column template limit is never exceeded.
        val fitsDirectly = tickers.size <= 8 &&
            (tickers.size * 52f) <= (widgetSize.height.value + 16f).coerceAtLeast(110f)

        Column(
            modifier = GlanceModifier
                .fillMaxSize()
                .background(cardBg)
                .cornerRadius(20.dp),
        ) {
            if (fitsDirectly) {
                Column(
                    modifier = GlanceModifier
                        .fillMaxSize()
                        .padding(vertical = 6.dp),
                ) {
                    tickers.forEachIndexed { index, item ->
                        Column(modifier = GlanceModifier.fillMaxWidth()) {
                            SleekTokenRow(context = context, item = item)
                            if (index < tickers.lastIndex) {
                                RowDivider(dividerCol)
                            }
                        }
                    }
                }
            } else {
                // Edge-to-edge LazyColumn with positive stable itemIds for overflowing watchlists
                LazyColumn(modifier = GlanceModifier.fillMaxSize()) {
                    itemsIndexed(
                        items = tickers,
                        itemId = { _, item -> item.marketKey.hashCode().toLong() and 0x7FFFFFFFL },
                    ) { index, item ->
                        Column(
                            modifier = GlanceModifier
                                .fillMaxWidth()
                                .padding(
                                    top = if (index == 0) 6.dp else 0.dp,
                                    bottom = if (index == tickers.lastIndex) 6.dp else 0.dp,
                                ),
                        ) {
                            SleekTokenRow(context = context, item = item)
                            if (index < tickers.lastIndex) {
                                RowDivider(dividerCol)
                            }
                        }
                    }
                }
            }
        }
    }

    @Composable
    private fun RowDivider(color: Color) {
        Box(
            modifier = GlanceModifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp),
        ) {
            Box(
                modifier = GlanceModifier
                    .fillMaxWidth()
                    .height(1.dp)
                    .background(color),
            ) {}
        }
    }

    @Composable
    private fun SleekTokenRow(context: Context, item: TickerSnapshotDto) {
        val textPrimary = Color(0xFFF3EEFA)
        val textMuted = Color(0xFF8C81A3)
        val upCol = Color(0xFF26A69A)
        val dnCol = Color(0xFFEF5350)
        val upPillBg = Color(0x2426A69A)
        val dnPillBg = Color(0x28EF5350)

        val isUp = item.changePct24h >= 0.0
        val deltaCol = if (isUp) upCol else dnCol
        val pillBg = if (isUp) upPillBg else dnPillBg

        // Strictly downscaled <= 64x64px (~16 KB) bitmap prevents Binder TransactionTooLargeException
        val officialBitmap = loadWidgetSafeLogoBitmap(context, item.marketKey, maxSizePx = 64)
            ?: loadWidgetSafeLogoBitmap(context, item.symbol, maxSizePx = 64)
        val drawableRes = resolveAssetDrawable(item.marketKey)
            ?: resolveAssetDrawable(item.symbol)

        val cleanSubtitle = item.displayName
            .substringBefore("(")
            .trim()
            .ifBlank { item.provider.replaceFirstChar { it.uppercase() } }

        val openChartIntent = Intent(context, MainActivity::class.java).apply {
            action = Intent.ACTION_VIEW
            data = Uri.parse("omacharts://widget/chart/${Uri.encode(item.marketKey)}")
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
            putExtra(MainActivity.EXTRA_MARKET_KEY, item.marketKey)
            putExtra(MainActivity.EXTRA_OPEN_TAB, MainActivity.TAB_CHART)
        }

        Row(
            modifier = GlanceModifier
                .fillMaxWidth()
                .padding(start = 14.dp, end = 16.dp, top = 9.dp, bottom = 9.dp)
                .clickable(actionStartActivity(openChartIntent)),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (officialBitmap != null) {
                Image(
                    provider = ImageProvider(officialBitmap),
                    contentDescription = item.symbol,
                    modifier = GlanceModifier
                        .size(32.dp)
                        .cornerRadius(16.dp),
                )
            } else if (drawableRes != null) {
                Image(
                    provider = ImageProvider(drawableRes),
                    contentDescription = item.symbol,
                    modifier = GlanceModifier.size(32.dp),
                )
            } else {
                val badgeBg = Color(parseHexColor(item.badgeColor, 0xFF7E22CE))
                val badgeText = item.symbol.substringBefore("-").take(2).uppercase()
                Box(
                    modifier = GlanceModifier
                        .size(32.dp)
                        .cornerRadius(16.dp)
                        .background(badgeBg),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = badgeText,
                        style = TextStyle(
                            color = ColorProvider(Color.White),
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Bold,
                        ),
                    )
                }
            }

            Spacer(GlanceModifier.width(11.dp))

            Column(modifier = GlanceModifier.defaultWeight()) {
                Text(
                    text = item.symbol,
                    maxLines = 1,
                    style = TextStyle(
                        color = ColorProvider(textPrimary),
                        fontSize = 14.5.sp,
                        fontWeight = FontWeight.Bold,
                    ),
                )
                Text(
                    text = cleanSubtitle,
                    maxLines = 1,
                    style = TextStyle(
                        color = ColorProvider(textMuted),
                        fontSize = 11.sp,
                    ),
                )
            }

            Spacer(GlanceModifier.width(8.dp))

            Column(horizontalAlignment = Alignment.End) {
                Text(
                    text = formatPrice(item.lastPrice, item.priceDecimals),
                    maxLines = 1,
                    style = TextStyle(
                        color = ColorProvider(textPrimary),
                        fontSize = 14.5.sp,
                        fontWeight = FontWeight.Bold,
                    ),
                )
                Spacer(GlanceModifier.height(2.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        text = formatSignedDelta(item.change24h, item.priceDecimals),
                        maxLines = 1,
                        style = TextStyle(
                            color = ColorProvider(textMuted),
                            fontSize = 10.5.sp,
                        ),
                    )
                    Spacer(GlanceModifier.width(5.dp))
                    Box(
                        modifier = GlanceModifier
                            .background(pillBg)
                            .cornerRadius(4.dp)
                            .padding(horizontal = 5.dp, vertical = 1.dp),
                    ) {
                        Text(
                            text = formatSignedPct(item.changePct24h),
                            maxLines = 1,
                            style = TextStyle(
                                color = ColorProvider(deltaCol),
                                fontSize = 10.5.sp,
                                fontWeight = FontWeight.Bold,
                            ),
                        )
                    }
                }
            }
        }
    }

    private fun defaultPlaceholderTickers(): List<TickerSnapshotDto> = listOf(
        TickerSnapshotDto("strike:BTC-USD", "strike", "BTC-USD", "Bitcoin", 60673.27, 59373.34, change24h = 1299.93, changePct24h = 2.19, priceDecimals = 2, badgeColor = "#F7931A"),
        TickerSnapshotDto("strike:ADA-USD", "strike", "ADA-USD", "Cardano", 0.1465, 0.1456, change24h = 0.0009, changePct24h = 0.62, priceDecimals = 4, badgeColor = "#0033AD"),
        TickerSnapshotDto("strike:NIGHT-USD", "strike", "NIGHT-USD", "Midnight", 0.05482, 0.05267, change24h = 0.00215, changePct24h = 4.08, priceDecimals = 5, badgeColor = "#12121A"),
        TickerSnapshotDto("strike:SOL-USD", "strike", "SOL-USD", "Solana", 142.84, 137.92, change24h = 4.92, changePct24h = 3.57, priceDecimals = 2, badgeColor = "#9945FF"),
    )

    companion object {
        val TICKERS_JSON_KEY = stringPreferencesKey("tickers_json")
        val UPDATED_AT_KEY = longPreferencesKey("updated_at_sec")
    }
}

class OmaWatchlistWidgetReceiver : GlanceAppWidgetReceiver() {
    override val glanceAppWidget: GlanceAppWidget = OmaWatchlistWidget()

    override fun onEnabled(context: Context) {
        super.onEnabled(context)
        WatchlistRefreshWorker.scheduleAutoRefresh(context)
        WatchlistRefreshWorker.triggerImmediate(context)
    }

    override fun onUpdate(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetIds: IntArray,
    ) {
        super.onUpdate(context, appWidgetManager, appWidgetIds)
        WatchlistRefreshWorker.scheduleAutoRefresh(context)
        WatchlistRefreshWorker.triggerImmediate(context)
    }

    override fun onAppWidgetOptionsChanged(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetId: Int,
        newOptions: Bundle,
    ) {
        super.onAppWidgetOptionsChanged(context, appWidgetManager, appWidgetId, newOptions)
        // Re-push cleanly on Galaxy Z Fold Cover <-> Unfolded display geometry transitions
        WatchlistRefreshWorker.scheduleAutoRefresh(context)
        WatchlistRefreshWorker.triggerImmediate(context)
    }

    override fun onDisabled(context: Context) {
        super.onDisabled(context)
        WatchlistRefreshWorker.cancelAutoRefresh(context)
    }
}
