package com.omacharts.android.widget

import android.appwidget.AppWidgetHostView
import android.appwidget.AppWidgetManager
import android.content.Context
import android.os.Bundle
import android.os.Parcel
import android.view.View
import android.widget.ListView
import android.widget.TextView
import androidx.test.core.app.ApplicationProvider
import com.omacharts.android.R
import com.omacharts.android.data.TickerSnapshotDto
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], application = android.app.Application::class)
class OmaWatchlistWidgetTest {

    @Test
    fun nativeScrollableListViewWidgetInflatesCleanlyWithAllRowsAndSmallParcelSize() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val tickers = listOf(
            TickerSnapshotDto(
                marketKey = "strike:BTC-USD",
                provider = "strike",
                symbol = "BTC-USD",
                displayName = "Bitcoin (Perp)",
                lastPrice = 91250.50,
                open24h = 89000.0,
                change24h = 2250.50,
                changePct24h = 2.53,
                priceDecimals = 2,
            ),
            TickerSnapshotDto(
                marketKey = "strike:NIGHT-USD",
                provider = "strike",
                symbol = "NIGHT-USD",
                displayName = "Midnight",
                lastPrice = 0.05260,
                open24h = 0.05390,
                change24h = -0.00130,
                changePct24h = -2.41,
                priceDecimals = 5,
            ),
            TickerSnapshotDto(
                marketKey = "gecko:EXOTIC-USD",
                provider = "gecko",
                symbol = "EXOTIC-USD",
                displayName = "Exotic Token",
                lastPrice = 1.2345,
                open24h = 1.2000,
                change24h = 0.0345,
                changePct24h = 2.88,
                priceDecimals = 4,
                badgeColor = "#9333EA",
            ),
        )

        val rv = OmaWatchlistWidget.buildRemoteViews(context, tickers)

        // 1. Inflate inside a real AppWidgetHostView (exact launcher path for inline RemoteCollectionItems)
        val hostView = AppWidgetHostView(context)
        val rootView = rv.apply(context, hostView)
        val listView = rootView.findViewById<ListView>(R.id.widget_list)
        assertNotNull("Scrollable ListView must exist", listView)
        val adapter = listView.adapter
        assertNotNull("Inline RemoteCollectionItems adapter must be attached", adapter)
        assertEquals("All 3 watchlist rows must be in scrollable adapter", 3, adapter.count)

        val firstRow = adapter.getView(0, null, listView)
        assertEquals("BTC-USD", firstRow.findViewById<TextView>(R.id.row_symbol).text.toString())
        assertEquals("Bitcoin", firstRow.findViewById<TextView>(R.id.row_subtitle).text.toString())
        assertEquals("91,250.50", firstRow.findViewById<TextView>(R.id.row_price).text.toString())
        assertEquals(View.VISIBLE, firstRow.findViewById<View>(R.id.row_divider).visibility)

        val lastRow = adapter.getView(2, null, listView)
        assertEquals("EXOTIC-USD", lastRow.findViewById<TextView>(R.id.row_symbol).text.toString())
        assertEquals("Divider on final row must be hidden", View.GONE, lastRow.findViewById<View>(R.id.row_divider).visibility)

        // 2. Verify Binder IPC Parcel size stays well under Android limit even at MAX_WIDGET_ROWS (20 rows)
        val twentyTickers = (0 until 20).map { i ->
            TickerSnapshotDto(
                marketKey = "gecko:TOK$i-USD",
                provider = "gecko",
                symbol = "TOK$i-USD",
                displayName = "Token $i",
                lastPrice = 10.0 + i,
                change24h = if (i % 2 == 0) 0.5 else -0.5,
                changePct24h = if (i % 2 == 0) 1.25 else -1.25,
                priceDecimals = 2,
                badgeColor = "#7E22CE",
            )
        }
        val maxRv = OmaWatchlistWidget.buildRemoteViews(context, twentyTickers)
        val parcel = Parcel.obtain()
        try {
            maxRv.writeToParcel(parcel, 0)
            val bytes = parcel.dataSize()
            assertTrue("20-row RemoteViews Parcel ($bytes B) must stay well under Binder IPC limit", bytes < 350_000)
        } finally {
            parcel.recycle()
        }
    }

    @Test
    fun pushWidgetIdsAndOptionsChangedSynchronouslyRenderScrollableCachedTickers() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val cached = listOf(
            TickerSnapshotDto(
                marketKey = "strike:ADA-USD",
                provider = "strike",
                symbol = "ADA-USD",
                displayName = "Cardano",
                lastPrice = 0.4215,
                open24h = 0.4100,
                change24h = 0.0115,
                changePct24h = 2.80,
                priceDecimals = 4,
            ),
        )
        WatchlistRefreshWorker.saveCachedTickers(context, cached)
        assertEquals(1, OmaWatchlistWidget.resolveCachedTickers(context).size)

        val appWidgetManager = AppWidgetManager.getInstance(context)
        val shadowManager = Shadows.shadowOf(appWidgetManager)
        val widgetId = shadowManager.createWidget(OmaWatchlistWidgetReceiver::class.java, R.layout.widget_watchlist_loading)

        // Push directly (same synchronous path invoked by onAppWidgetOptionsChanged on Z Fold unfold)
        OmaWatchlistWidget.pushWidgetIds(context, appWidgetManager, intArrayOf(widgetId))
        val renderedView = shadowManager.getViewFor(widgetId)
        assertNotNull("Widget view must be synchronously rendered", renderedView)
        val listView = renderedView.findViewById<ListView>(R.id.widget_list)
        assertNotNull(listView.adapter)
        assertEquals(1, listView.adapter.count)
        assertEquals("ADA-USD", listView.adapter.getView(0, null, listView).findViewById<TextView>(R.id.row_symbol).text.toString())

        // Verify Cover -> Unfolded onAppWidgetOptionsChanged synchronously redraws even when throttled
        val foldOptions = Bundle().apply {
            putInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 320)
            putInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT, 240)
        }
        val receiver = OmaWatchlistWidgetReceiver()
        receiver.onAppWidgetOptionsChanged(context, appWidgetManager, widgetId, foldOptions)
        val unfoldedView = shadowManager.getViewFor(widgetId)
        assertNotNull("Unfold options change must immediately render scrollable widget view", unfoldedView)
        val unfoldedList = unfoldedView.findViewById<ListView>(R.id.widget_list)
        assertEquals(1, unfoldedList.adapter.count)
        assertEquals("ADA-USD", unfoldedList.adapter.getView(0, null, unfoldedList).findViewById<TextView>(R.id.row_symbol).text.toString())
    }
}
