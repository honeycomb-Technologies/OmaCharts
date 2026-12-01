package com.omacharts.android.ui

import android.util.LruCache
import com.omacharts.android.data.ChartBundleDto

data class ViewportSnapshot(
    val visStart: Double,
    val visCount: Double,
    val autoScale: Boolean,
    val logScale: Boolean,
    val manualPMin: Double,
    val manualPMax: Double,
)

data class CachedChartSession(
    val bundle: ChartBundleDto,
    val viewport: ViewportSnapshot,
)

/**
 * Process-scoped LRU cache holding the most recent chart bundles & viewport positions so switching
 * bottom tabs (`Watchlist` <-> `Chart` <-> `Menu`) or toggling between symbols/timeframes restores
 * in <1ms with zero loading spinner while refreshing live ticks silently in the background.
 */
object ChartSessionCache {
    private val cache = LruCache<String, CachedChartSession>(8)

    fun sessionKey(marketKey: String, timeframe: String, priceSourceParam: String): String =
        "$marketKey|$timeframe|$priceSourceParam"

    fun get(sessionKey: String): CachedChartSession? = synchronized(cache) {
        cache.get(sessionKey)
    }

    fun put(sessionKey: String, bundle: ChartBundleDto, viewport: ChartViewportState) {
        if (bundle.candles.isEmpty()) return
        val snap = ViewportSnapshot(
            visStart = viewport.visStart,
            visCount = viewport.visCount,
            autoScale = viewport.autoScale,
            logScale = viewport.logScale,
            manualPMin = viewport.manualPMin,
            manualPMax = viewport.manualPMax,
        )
        synchronized(cache) {
            cache.put(sessionKey, CachedChartSession(bundle, snap))
        }
    }

    fun applySnapshot(viewport: ChartViewportState, snap: ViewportSnapshot, candleCount: Int) {
        viewport.visStart = snap.visStart
        viewport.visCount = snap.visCount
        viewport.autoScale = snap.autoScale
        viewport.logScale = snap.logScale
        viewport.manualPMin = snap.manualPMin
        viewport.manualPMax = snap.manualPMax
        viewport.clampHorizontal(candleCount)
    }
}
