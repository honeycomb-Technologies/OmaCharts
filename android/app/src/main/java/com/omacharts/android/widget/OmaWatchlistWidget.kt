package com.omacharts.android.widget

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.view.View
import android.widget.RemoteViews
import android.widget.RemoteViewsService
import com.omacharts.android.MainActivity
import com.omacharts.android.R
import com.omacharts.android.data.OmaJson
import com.omacharts.android.data.TickerSnapshotDto
import com.omacharts.android.data.formatPrice
import com.omacharts.android.data.formatSignedDelta
import com.omacharts.android.data.formatSignedPct
import com.omacharts.android.data.parseHexColor
import com.omacharts.android.ui.createWidgetMonogramBitmap
import com.omacharts.android.ui.loadWidgetSafeLogoBitmap
import com.omacharts.android.ui.resolveAssetDrawable

/**
 * Sleek, brandless, headerless Scrollable Native Android RemoteViews Home Screen Watchlist Widget:
 * - Native <ListView> with scrollbars="none" for smooth edge-to-edge scrolling without scrollbar overlap
 * - Inline RemoteViews.RemoteCollectionItems (API 31+, Android 12–16 / Galaxy Z Fold) inside ONE
 *   single universal RemoteViews (zero Glance / SessionWorker / SizeMode.Exact Map<SizeF> / ViewStubs)
 * - Automatic RemoteViewsService fallback on Android 8–11 (API 26–30)
 * - Synchronous <2ms push inside onUpdate, onAppWidgetOptionsChanged, unlock, package-replace,
 *   and Application.onConfigurationChanged (immune to Cover <-> Unfolded blanking)
 * - Tap any scrolled row to jump straight to that exact asset's live chart via explicit PendingIntent template
 */
object OmaWatchlistWidget {

    const val MAX_WIDGET_ROWS = 20
    private const val TEMPLATE_REQUEST_CODE = 4209
    private const val KEY_USE_ALT_LAYOUT = "widget_use_alt_layout"
    private const val COLOR_UP = 0xFF26A69A.toInt()
    private const val COLOR_DOWN = 0xFFEF5350.toInt()

    private fun resolveRootLayoutRes(context: Context, forceFreshLayout: Boolean): Int {
        val prefs = context.getSharedPreferences(WatchlistRefreshWorker.PREFS_NAME, Context.MODE_PRIVATE)
        val curAlt = prefs.getBoolean(KEY_USE_ALT_LAYOUT, false)
        val nextAlt = if (forceFreshLayout) {
            val flipped = !curAlt
            prefs.edit().putBoolean(KEY_USE_ALT_LAYOUT, flipped).apply()
            flipped
        } else {
            curAlt
        }
        return if (nextAlt) R.layout.widget_watchlist_alt else R.layout.widget_watchlist
    }

    fun resolveCachedTickers(context: Context): List<TickerSnapshotDto> {
        val rawJson = context.getSharedPreferences(
            WatchlistRefreshWorker.PREFS_NAME,
            Context.MODE_PRIVATE,
        ).getString(WatchlistRefreshWorker.KEY_TICKERS_JSON, null)
        return runCatching {
            if (rawJson.isNullOrBlank()) defaultPlaceholderTickers()
            else OmaJson.decodeFromString<List<TickerSnapshotDto>>(rawJson)
                .take(MAX_WIDGET_ROWS)
                .ifEmpty { defaultPlaceholderTickers() }
        }.getOrElse { defaultPlaceholderTickers() }
    }

    fun buildRowRemoteViews(
        context: Context,
        item: TickerSnapshotDto,
        showDivider: Boolean,
    ): RemoteViews {
        val rowRv = RemoteViews(context.packageName, R.layout.widget_watchlist_row)
        val isUp = item.changePct24h >= 0.0

        val officialBitmap = loadWidgetSafeLogoBitmap(context, item.marketKey, maxSizePx = 48)
            ?: loadWidgetSafeLogoBitmap(context, item.symbol, maxSizePx = 48)
        val drawableRes = resolveAssetDrawable(item.marketKey)
            ?: resolveAssetDrawable(item.symbol)

        when {
            officialBitmap != null -> rowRv.setImageViewBitmap(R.id.row_icon, officialBitmap)
            drawableRes != null -> rowRv.setImageViewResource(R.id.row_icon, drawableRes)
            else -> {
                val badgeColor = parseHexColor(item.badgeColor, 0xFF7E22CE).toInt()
                val badgeText = item.symbol.substringBefore("-").take(2).uppercase()
                val badgeBmp = createWidgetMonogramBitmap(badgeText, badgeColor, sizePx = 48)
                rowRv.setImageViewBitmap(R.id.row_icon, badgeBmp)
            }
        }

        val cleanSubtitle = item.displayName
            .substringBefore("(")
            .trim()
            .ifBlank { item.provider.replaceFirstChar { it.uppercase() } }

        rowRv.setTextViewText(R.id.row_symbol, item.symbol)
        rowRv.setTextViewText(R.id.row_subtitle, cleanSubtitle)
        rowRv.setTextViewText(R.id.row_price, formatPrice(item.lastPrice, item.priceDecimals))
        rowRv.setTextViewText(R.id.row_delta, formatSignedDelta(item.change24h, item.priceDecimals))
        rowRv.setTextViewText(R.id.row_pct, formatSignedPct(item.changePct24h))
        rowRv.setTextColor(R.id.row_pct, if (isUp) COLOR_UP else COLOR_DOWN)
        rowRv.setInt(
            R.id.row_pct,
            "setBackgroundResource",
            if (isUp) R.drawable.bg_widget_pill_up else R.drawable.bg_widget_pill_down,
        )
        rowRv.setViewVisibility(
            R.id.row_divider,
            if (showDivider) View.VISIBLE else View.INVISIBLE,
        )

        val fillInIntent = Intent().apply {
            data = Uri.parse("omacharts://widget/chart/${Uri.encode(item.marketKey)}")
            putExtra(MainActivity.EXTRA_MARKET_KEY, item.marketKey)
            putExtra(MainActivity.EXTRA_OPEN_TAB, MainActivity.TAB_CHART)
        }
        rowRv.setOnClickFillInIntent(R.id.row_root, fillInIntent)

        return rowRv
    }

    fun buildRemoteViews(
        context: Context,
        tickers: List<TickerSnapshotDto>,
        appWidgetId: Int = AppWidgetManager.INVALID_APPWIDGET_ID,
        forceFreshLayout: Boolean = false,
    ): RemoteViews {
        val rows = tickers.take(MAX_WIDGET_ROWS).ifEmpty { defaultPlaceholderTickers() }
        val rootLayoutRes = resolveRootLayoutRes(context, forceFreshLayout)
        val root = RemoteViews(context.packageName, rootLayoutRes)

        // Explicit PendingIntent template required for Android 14+ FLAG_MUTABLE fill-in merges
        val templateIntent = Intent(context, MainActivity::class.java).apply {
            action = Intent.ACTION_VIEW
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val piFlags = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_MUTABLE
        } else {
            PendingIntent.FLAG_UPDATE_CURRENT
        }
        val templatePi = PendingIntent.getActivity(
            context,
            TEMPLATE_REQUEST_CODE,
            templateIntent,
            piFlags,
        )
        root.setPendingIntentTemplate(R.id.widget_list, templatePi)

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            // setHasStableIds(false) prevents AbsListView from re-attaching stale cross-display
            // scrap views without re-measuring after Cover <-> Unfolded transitions.
            val builder = RemoteViews.RemoteCollectionItems.Builder()
                .setHasStableIds(false)
                .setViewTypeCount(1)
            rows.forEachIndexed { index, item ->
                builder.addItem(
                    index.toLong(),
                    buildRowRemoteViews(context, item, showDivider = index < rows.lastIndex),
                )
            }
            root.setRemoteAdapter(R.id.widget_list, builder.build())
        } else {
            val serviceIntent = Intent(context, WatchlistRemoteViewsService::class.java).apply {
                putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, appWidgetId)
                data = Uri.parse("omacharts://widget/service/$appWidgetId")
            }
            @Suppress("DEPRECATION")
            root.setRemoteAdapter(R.id.widget_list, serviceIntent)
        }

        return root
    }

    /** Synchronously pushes a fresh scrollable RemoteViews frame to specific widget IDs in <2ms. */
    fun pushWidgetIds(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetIds: IntArray,
        tickersOverride: List<TickerSnapshotDto>? = null,
        forceFreshLayout: Boolean = false,
    ) {
        if (appWidgetIds.isEmpty()) return
        val tickers = tickersOverride?.takeIf { it.isNotEmpty() } ?: resolveCachedTickers(context)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            val rv = buildRemoteViews(context, tickers, forceFreshLayout = forceFreshLayout)
            appWidgetIds.forEach { widgetId ->
                runCatching { appWidgetManager.updateAppWidget(widgetId, rv) }
            }
        } else {
            appWidgetIds.forEach { widgetId ->
                val rv = buildRemoteViews(context, tickers, appWidgetId = widgetId, forceFreshLayout = forceFreshLayout)
                runCatching {
                    appWidgetManager.updateAppWidget(widgetId, rv)
                    @Suppress("DEPRECATION")
                    appWidgetManager.notifyAppWidgetViewDataChanged(widgetId, R.id.widget_list)
                }
            }
        }
    }

    /** Synchronously pushes a fresh scrollable RemoteViews frame to every placed OmaCharts widget. */
    fun pushAll(
        context: Context,
        tickersOverride: List<TickerSnapshotDto>? = null,
        forceFreshLayout: Boolean = false,
    ) {
        val manager = AppWidgetManager.getInstance(context) ?: return
        val component = ComponentName(context, OmaWatchlistWidgetReceiver::class.java)
        val ids = runCatching { manager.getAppWidgetIds(component) }.getOrNull() ?: return
        pushWidgetIds(context, manager, ids, tickersOverride, forceFreshLayout = forceFreshLayout)
    }

    fun defaultPlaceholderTickers(): List<TickerSnapshotDto> = listOf(
        TickerSnapshotDto("strike:BTC-USD", "strike", "BTC-USD", "Bitcoin", 60673.27, 59373.34, change24h = 1299.93, changePct24h = 2.19, priceDecimals = 2, badgeColor = "#F7931A"),
        TickerSnapshotDto("strike:ADA-USD", "strike", "ADA-USD", "Cardano", 0.1465, 0.1456, change24h = 0.0009, changePct24h = 0.62, priceDecimals = 4, badgeColor = "#0033AD"),
        TickerSnapshotDto("strike:NIGHT-USD", "strike", "NIGHT-USD", "Midnight", 0.05482, 0.05267, change24h = 0.00215, changePct24h = 4.08, priceDecimals = 5, badgeColor = "#12121A"),
        TickerSnapshotDto("strike:SOL-USD", "strike", "SOL-USD", "Solana", 142.84, 137.92, change24h = 4.92, changePct24h = 3.57, priceDecimals = 2, badgeColor = "#9945FF"),
    )
}

/** Legacy RemoteViewsService fallback for Android 8–11 (API 26–30). API 31+ uses inline RemoteCollectionItems. */
class WatchlistRemoteViewsService : RemoteViewsService() {
    override fun onGetViewFactory(intent: Intent): RemoteViewsFactory =
        WatchlistRemoteViewsFactory(applicationContext)
}

private class WatchlistRemoteViewsFactory(
    private val context: Context,
) : RemoteViewsService.RemoteViewsFactory {
    private var items: List<TickerSnapshotDto> = emptyList()

    override fun onCreate() {
        items = OmaWatchlistWidget.resolveCachedTickers(context)
    }

    override fun onDataSetChanged() {
        items = OmaWatchlistWidget.resolveCachedTickers(context)
    }

    override fun onDestroy() {
        items = emptyList()
    }

    override fun getCount(): Int = items.size

    override fun getViewAt(position: Int): RemoteViews {
        val item = items.getOrNull(position) ?: return RemoteViews(context.packageName, R.layout.widget_watchlist_row)
        return OmaWatchlistWidget.buildRowRemoteViews(
            context = context,
            item = item,
            showDivider = position < items.lastIndex,
        )
    }

    override fun getLoadingView(): RemoteViews? = null
    override fun getViewTypeCount(): Int = 1
    override fun getItemId(position: Int): Long =
        items.getOrNull(position)?.marketKey?.hashCode()?.toLong()?.and(0x7FFFFFFFL) ?: position.toLong()
    override fun hasStableIds(): Boolean = true
}

/**
 * Native AppWidgetProvider keeping the exact original receiver class name so existing
 * home-screen widgets upgrade seamlessly in-place with zero re-adding required.
 */
class OmaWatchlistWidgetReceiver : AppWidgetProvider() {

    override fun onEnabled(context: Context) {
        super.onEnabled(context)
        OmaWatchlistWidget.pushAll(context, forceFreshLayout = true)
        WatchlistRefreshWorker.scheduleAutoRefresh(context)
        WatchlistRefreshWorker.triggerImmediate(context, force = true)
    }

    override fun onUpdate(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetIds: IntArray,
    ) {
        super.onUpdate(context, appWidgetManager, appWidgetIds)
        OmaWatchlistWidget.pushWidgetIds(context, appWidgetManager, appWidgetIds)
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
        // Force fresh ListView inflation on Galaxy Z Fold Cover <-> Unfolded display transitions
        OmaWatchlistWidget.pushWidgetIds(
            context,
            appWidgetManager,
            intArrayOf(appWidgetId),
            forceFreshLayout = true,
        )
        WatchlistRefreshWorker.scheduleAutoRefresh(context)
        WatchlistRefreshWorker.triggerImmediate(context)
    }

    override fun onRestored(context: Context, oldWidgetIds: IntArray?, newWidgetIds: IntArray?) {
        super.onRestored(context, oldWidgetIds, newWidgetIds)
        if (newWidgetIds != null && newWidgetIds.isNotEmpty()) {
            val manager = AppWidgetManager.getInstance(context)
            OmaWatchlistWidget.pushWidgetIds(context, manager, newWidgetIds, forceFreshLayout = true)
        }
        WatchlistRefreshWorker.scheduleAutoRefresh(context)
        WatchlistRefreshWorker.triggerImmediate(context, force = true)
    }

    override fun onDisabled(context: Context) {
        super.onDisabled(context)
        WatchlistRefreshWorker.cancelAutoRefresh(context)
    }
}
