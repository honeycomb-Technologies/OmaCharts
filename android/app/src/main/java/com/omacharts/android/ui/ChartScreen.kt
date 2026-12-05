package com.omacharts.android.ui

import android.content.Context
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.ALL_STANDARD_TIMEFRAMES
import com.omacharts.android.data.CandleStyleMode
import com.omacharts.android.data.ChartBundleDto
import com.omacharts.android.data.ChartPt
import com.omacharts.android.data.DEFAULT_PINNED_TIMEFRAMES
import com.omacharts.android.data.DrawingDto
import com.omacharts.android.data.DynamicVrvpResult
import com.omacharts.android.data.IndicatorConfigDto
import com.omacharts.android.data.MagnetMode
import com.omacharts.android.data.MobileDrawingTool
import com.omacharts.android.data.StrikePriceSource
import com.omacharts.android.data.computeDynamicVrvp
import com.omacharts.android.data.computeHeikinAshi
import com.omacharts.android.data.createDrawing
import com.omacharts.android.data.defaultDecimalsForMarket
import com.omacharts.android.data.sortTimeframesChronologically
import com.omacharts.android.nativebridge.OmaCoreBridge
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.round

@Composable
fun ChartScreen(
    marketKey: String,
    timeframe: String,
    palette: OmaPalette,
    onTimeframeChange: (String) -> Unit,
    onOpenSymbolPicker: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val haptic = LocalHapticFeedback.current
    val density = LocalDensity.current
    val prefs = remember { context.getSharedPreferences("omacharts_prefs", Context.MODE_PRIVATE) }
    val drawCache = remember { ChartDrawCache() }

    var candleStyle by remember {
        val saved = prefs.getString("candle_style", null)
        mutableStateOf(CandleStyleMode.entries.firstOrNull { it.name == saved } ?: CandleStyleMode.CANDLES)
    }
    var priceSource by remember {
        val saved = prefs.getString("price_source", null)
        mutableStateOf(StrikePriceSource.entries.firstOrNull { it.name == saved } ?: StrikePriceSource.MARK)
    }
    var magnetMode by remember {
        val saved = prefs.getString("magnet_mode", null)
        mutableStateOf(MagnetMode.entries.firstOrNull { it.name == saved } ?: MagnetMode.WEAK)
    }
    LaunchedEffect(candleStyle) { prefs.edit().putString("candle_style", candleStyle.name).apply() }
    LaunchedEffect(priceSource) { prefs.edit().putString("price_source", priceSource.name).apply() }
    LaunchedEffect(magnetMode) { prefs.edit().putString("magnet_mode", magnetMode.name).apply() }

    val initialSessionKey = ChartSessionCache.sessionKey(marketKey, timeframe, priceSource.param)
    val initialCached = remember(initialSessionKey) { ChartSessionCache.get(initialSessionKey) }

    var bundle by remember { mutableStateOf(initialCached?.bundle) }
    var loading by remember { mutableStateOf(initialCached == null) }
    var loadingHistory by remember { mutableStateOf(false) }

    var pinnedTimeframes by remember {
        val raw = prefs.getString("pinned_tfs", null)
        val initial = if (raw == null) {
            DEFAULT_PINNED_TIMEFRAMES
        } else {
            sortTimeframesChronologically(raw.split(',').map { it.trim() }.filter { it.isNotEmpty() })
        }
        mutableStateOf(initial)
    }
    var customTimeframes by remember {
        val raw = prefs.getString("custom_tfs", "") ?: ""
        val std = ALL_STANDARD_TIMEFRAMES.toSet()
        val parsed = sortTimeframesChronologically(raw.split(',').map { it.trim() }.filter { it.isNotEmpty() })
            .filterNot { it in std }
        mutableStateOf(parsed)
    }
    var showTimeframeSheet by remember { mutableStateOf(false) }
    var showIndicatorsSheet by remember { mutableStateOf(false) }
    var inspectIndicatorId by remember { mutableStateOf<String?>(null) }
    var showAlertsSheet by remember { mutableStateOf(false) }
    var alarmSeed by remember { mutableStateOf(AlarmSheetSeed()) }
    var showCompactDrawStrip by remember { mutableStateOf(false) }
    var openFlyoutGroup by remember { mutableStateOf<DrawingToolGroup?>(null) }

    var localDrawings by remember { mutableStateOf(initialCached?.bundle?.drawings.orEmpty()) }
    var undoStack by remember { mutableStateOf<List<List<DrawingDto>>>(emptyList()) }
    var activeTool by remember { mutableStateOf(MobileDrawingTool.CURSOR) }
    var selectedDrawingId by remember { mutableStateOf<String?>(null) }
    var saveDrawingJob by remember { mutableStateOf<Job?>(null) }
    val suppressDrawingSyncUntilMs = remember { LongArray(1) }
    var draftPreview by remember { mutableStateOf<DrawingDraftPreview?>(null) }
    var pendingAnchor1 by remember { mutableStateOf<ChartPt?>(null) }
    var pendingAnchor2 by remember { mutableStateOf<ChartPt?>(null) }
    var pendingTextPoint by remember { mutableStateOf<ChartPt?>(null) }
    var textNoteInput by remember { mutableStateOf("") }
    var reloadNonce by remember { mutableIntStateOf(0) }

    val viewport = remember {
        ChartViewportState().also { vp ->
            if (initialCached != null) {
                ChartSessionCache.applySnapshot(vp, initialCached.viewport, initialCached.bundle.candles.size)
            }
        }
    }
    var flingJob by remember { mutableStateOf<Job?>(null) }
    var plotSize by remember { mutableStateOf(IntSize.Zero) }
    val gestureActiveRef = remember { BooleanArray(1) }
    var historyExhausted by remember(marketKey, timeframe, priceSource) { mutableStateOf(false) }
    val backfillRetryAtMs = remember(marketKey, timeframe, priceSource) { LongArray(1) }
    val currentSessionKey = ChartSessionCache.sessionKey(marketKey, timeframe, priceSource.param)
    val activeSessionKey by rememberUpdatedState(currentSessionKey)

    var crosshairIdx by remember { mutableStateOf<Int?>(null) }
    var crosshairPrice by remember { mutableStateOf<Double?>(null) }

    // Persist active viewport into process RAM cache when leaving ChartScreen or switching symbol/TF
    DisposableEffect(currentSessionKey) {
        onDispose {
            bundle?.let { b ->
                if (b.marketKey == marketKey && b.timeframe == timeframe) {
                    ChartSessionCache.put(currentSessionKey, b, viewport)
                }
            }
        }
    }

    // Native Android back behavior for floating chart tool/selection overlays
    BackHandler(enabled = openFlyoutGroup != null || selectedDrawingId != null || activeTool != MobileDrawingTool.CURSOR) {
        when {
            openFlyoutGroup != null -> openFlyoutGroup = null
            selectedDrawingId != null -> selectedDrawingId = null
            activeTool != MobileDrawingTool.CURSOR -> {
                activeTool = MobileDrawingTool.CURSOR
                pendingAnchor1 = null
                pendingAnchor2 = null
                draftPreview = null
            }
        }
    }

    fun shouldBackfillLeftEdge(candleCount: Int): Boolean {
        if (candleCount <= 0 || candleCount >= 50_000) return false
        val threshold = max(120.0, viewport.visCount * 0.65)
        return viewport.visStart < threshold
    }

    lateinit var backfillOlderHistory: () -> Unit

    fun applyFetchedBundle(
        fetched: ChartBundleDto,
        resetViewport: Boolean,
        prependMode: Boolean = false,
        sessionKey: String = activeSessionKey,
    ) {
        if (sessionKey != activeSessionKey || fetched.candles.isEmpty()) return
        val prevCount = bundle?.candles?.size ?: 0
        val prevFirstTime = bundle?.candles?.firstOrNull()?.time
        val prevLastTime = bundle?.candles?.lastOrNull()?.time
        if (!resetViewport && prevCount > 0 && fetched.candles.size < prevCount) return

        bundle = fetched
        if (fetched.triggeredAlerts.isNotEmpty()) {
            AlertNotificationHelper.showTriggeredAlarms(context, fetched.triggeredAlerts)
        }
        val editingDrawings = draftPreview != null ||
            selectedDrawingId != null ||
            System.currentTimeMillis() < suppressDrawingSyncUntilMs[0]
        if (!editingDrawings) {
            localDrawings = fetched.drawings
        }
        val nextCount = fetched.candles.size
        if (resetViewport || prevCount == 0) {
            viewport.fitToLatest(nextCount)
            ChartSessionCache.put(sessionKey, fetched, viewport)
            return
        }

        var prepended = 0
        if (prevFirstTime != null) {
            val newFirstIdx = fetched.candles.indexOfFirst { it.time >= prevFirstTime }
            if (newFirstIdx > 0) {
                prepended = newFirstIdx
                viewport.visStart += newFirstIdx.toDouble()
            }
        }
        val appendedRight = if (prevLastTime != null) {
            val prevLastNewIdx = fetched.candles.indexOfLast { it.time <= prevLastTime }
            if (prevLastNewIdx >= 0) (nextCount - 1 - prevLastNewIdx).coerceAtLeast(0) else 0
        } else 0
        if (appendedRight > 0 && viewport.visStart + viewport.visCount >= (prevCount + prepended) - 2.5) {
            viewport.visStart += appendedRight.toDouble()
        }
        viewport.clampHorizontal(nextCount)
        ChartSessionCache.put(sessionKey, fetched, viewport)

        if (prependMode) {
            if (prepended == 0) {
                historyExhausted = true
            } else if (shouldBackfillLeftEdge(nextCount)) {
                backfillOlderHistory()
            }
        }
    }

    /** Recomputes bundle strictly from local SQLite cache (<15ms, zero network round-trip). */
    fun reloadFromLocalCache() {
        val sess = activeSessionKey
        scope.launch {
            val local = OmaCoreBridge.loadCachedChartBundle(context, marketKey, timeframe, priceSource.param)
            if (local.candles.isNotEmpty()) {
                applyFetchedBundle(local, resetViewport = false, sessionKey = sess)
            }
        }
    }

    backfillOlderHistory = {
        val curCandles = bundle?.candles
        val earliest = curCandles?.firstOrNull()?.time ?: 0L
        val nowMs = System.currentTimeMillis()
        if (
            curCandles != null &&
            earliest > 0L &&
            curCandles.size < 50_000 &&
            !loading &&
            !loadingHistory &&
            !historyExhausted &&
            nowMs >= backfillRetryAtMs[0]
        ) {
            val sess = activeSessionKey
            loadingHistory = true
            scope.launch {
                val fetched = OmaCoreBridge.loadChartBundle(context, marketKey, timeframe, priceSource.param, earliest)
                loadingHistory = false
                if (sess == activeSessionKey) {
                    if (fetched.candles.isEmpty()) {
                        backfillRetryAtMs[0] = System.currentTimeMillis() + 2500L
                    } else {
                        applyFetchedBundle(fetched, resetViewport = false, prependMode = true, sessionKey = sess)
                    }
                }
            }
        }
    }

    // Cache-first instant hydration (RAM -> SQLite -2L -> smart network 0L -> 4s live tick -1L)
    LaunchedEffect(marketKey, timeframe, priceSource, reloadNonce) {
        val sess = ChartSessionCache.sessionKey(marketKey, timeframe, priceSource.param)
        crosshairIdx = null
        crosshairPrice = null
        selectedDrawingId = null
        openFlyoutGroup = null
        pendingAnchor1 = null
        pendingAnchor2 = null
        draftPreview = null
        historyExhausted = false
        backfillRetryAtMs[0] = 0L
        loadingHistory = false
        flingJob?.cancel()

        val ramHit = ChartSessionCache.get(sess)
        var renderedCache = false
        if (ramHit != null && ramHit.bundle.candles.isNotEmpty()) {
            bundle = ramHit.bundle
            localDrawings = ramHit.bundle.drawings
            ChartSessionCache.applySnapshot(viewport, ramHit.viewport, ramHit.bundle.candles.size)
            loading = false
            renderedCache = true
        } else {
            // Clear stale previous-symbol candles immediately so BTC bars never display under NIGHT header
            bundle = null
            localDrawings = emptyList()
            loading = true
            // Fast local SQLite cache path (<15ms, zero network I/O)
            val diskCached = OmaCoreBridge.loadCachedChartBundle(context, marketKey, timeframe, priceSource.param)
            if (diskCached.candles.isNotEmpty()) {
                applyFetchedBundle(diskCached, resetViewport = true, sessionKey = sess)
                loading = false
                renderedCache = true
            }
        }

        // Smart network refresh (gap-fill when SQLite is warm, full 1500 bars on brand-new symbol)
        val liveInitial = OmaCoreBridge.loadChartBundle(context, marketKey, timeframe, priceSource.param, 0L)
        if (liveInitial.candles.isNotEmpty()) {
            applyFetchedBundle(liveInitial, resetViewport = !renderedCache, sessionKey = sess)
        }
        loading = false

        while (true) {
            delay(4000L)
            if (gestureActiveRef[0] || loadingHistory) continue
            val updated = OmaCoreBridge.loadChartBundle(context, marketKey, timeframe, priceSource.param, -1L)
            if (!gestureActiveRef[0]) {
                applyFetchedBundle(updated, resetViewport = false, sessionKey = sess)
            }
        }
    }

    fun pushUndoSnapshot() {
        undoStack = (undoStack + listOf(localDrawings)).takeLast(20)
    }

    fun commitDrawing(
        drawing: DrawingDto,
        selectAfter: Boolean = true,
        recordUndo: Boolean = true,
        debounceMs: Long = 0L,
    ) {
        if (recordUndo) pushUndoSnapshot()
        suppressDrawingSyncUntilMs[0] = System.currentTimeMillis() + 6000L
        localDrawings = localDrawings.filterNot { it.id == drawing.id } + drawing
        if (selectAfter) selectedDrawingId = drawing.id
        saveDrawingJob?.cancel()
        saveDrawingJob = scope.launch {
            if (debounceMs > 0L) delay(debounceMs)
            OmaCoreBridge.saveDrawing(context, drawing)
            suppressDrawingSyncUntilMs[0] = System.currentTimeMillis() + 2500L
        }
    }

    fun deleteSelectedDrawing(id: String) {
        pushUndoSnapshot()
        suppressDrawingSyncUntilMs[0] = System.currentTimeMillis() + 6000L
        localDrawings = localDrawings.filterNot { it.id == id }
        if (selectedDrawingId == id) selectedDrawingId = null
        saveDrawingJob?.cancel()
        scope.launch {
            OmaCoreBridge.removeDrawing(context, id)
            suppressDrawingSyncUntilMs[0] = System.currentTimeMillis() + 2500L
        }
    }

    fun undoLastDrawingChange() {
        val prev = undoStack.lastOrNull() ?: return
        undoStack = undoStack.dropLast(1)
        suppressDrawingSyncUntilMs[0] = System.currentTimeMillis() + 6000L
        val removedIds = localDrawings.map { it.id }.toSet() - prev.map { it.id }.toSet()
        localDrawings = prev
        selectedDrawingId = null
        saveDrawingJob?.cancel()
        scope.launch {
            removedIds.forEach { OmaCoreBridge.removeDrawing(context, it) }
            prev.forEach { OmaCoreBridge.saveDrawing(context, it) }
            suppressDrawingSyncUntilMs[0] = System.currentTimeMillis() + 2500L
        }
    }

    fun updateIndicatorConfig(nextCfg: IndicatorConfigDto) {
        val cur = bundle
        if (cur != null) bundle = cur.copy(indicators = nextCfg)
        val sess = activeSessionKey
        scope.launch {
            OmaCoreBridge.saveIndicators(context, nextCfg)
            // Instant local cache recompute (<15ms, zero network round-trip!)
            val recomputed = OmaCoreBridge.loadCachedChartBundle(context, marketKey, timeframe, priceSource.param)
            if (recomputed.candles.isNotEmpty()) {
                applyFetchedBundle(recomputed, resetViewport = false, sessionKey = sess)
            }
        }
    }

    fun selectDrawingTool(tool: MobileDrawingTool) {
        activeTool = tool
        pendingAnchor1 = null
        pendingAnchor2 = null
        draftPreview = null
        if (tool != MobileDrawingTool.CURSOR) {
            selectedDrawingId = null
            crosshairIdx = null
            crosshairPrice = null
        }
    }

    fun clearMarketDrawings() {
        pushUndoSnapshot()
        suppressDrawingSyncUntilMs[0] = System.currentTimeMillis() + 6000L
        localDrawings = emptyList()
        selectedDrawingId = null
        scope.launch { OmaCoreBridge.clearAllDrawings(context, marketKey) }
    }

    fun startKineticFling(velocityPxPerSec: Float) {
        flingJob?.cancel()
        if (abs(velocityPxPerSec) < 80f) return
        flingJob = scope.launch {
            var vel = velocityPxPerSec
            var lastNanos = withFrameNanos { it }
            while (abs(vel) > 35f) {
                val nowNanos = withFrameNanos { it }
                val dt = ((nowNanos - lastNanos) / 1_000_000_000f).coerceIn(0.001f, 0.05f)
                lastNanos = nowNanos
                val n = bundle?.candles?.size ?: break
                val w = plotSize.width.toFloat()
                if (w <= 1f || n <= 0) break
                viewport.panHorizontalPx(vel * dt, w, n)
                if (shouldBackfillLeftEdge(n)) backfillOlderHistory()
                vel *= Math.pow(0.045, dt.toDouble()).toFloat()
            }
        }
    }

    fun savePinnedTimeframes(next: List<String>) {
        val sorted = sortTimeframesChronologically(next)
        pinnedTimeframes = sorted
        prefs.edit().putString("pinned_tfs", sorted.joinToString(",")).apply()
    }

    fun saveCustomTimeframes(next: List<String>) {
        val std = ALL_STANDARD_TIMEFRAMES.toSet()
        val sorted = sortTimeframesChronologically(next).filterNot { it in std }
        customTimeframes = sorted
        prefs.edit().putString("custom_tfs", sorted.joinToString(",")).apply()
    }

    fun togglePinTimeframe(tf: String) {
        savePinnedTimeframes(if (tf in pinnedTimeframes) pinnedTimeframes.filterNot { it == tf } else pinnedTimeframes + tf)
    }

    fun addCustomTimeframe(tf: String) {
        if (tf !in ALL_STANDARD_TIMEFRAMES) saveCustomTimeframes(customTimeframes + tf)
        if (tf !in pinnedTimeframes) savePinnedTimeframes(pinnedTimeframes + tf)
        onTimeframeChange(tf)
        showTimeframeSheet = false
    }

    fun deleteCustomTimeframe(tf: String) {
        saveCustomTimeframes(customTimeframes.filterNot { it == tf })
        val nextPinned = sortTimeframesChronologically(pinnedTimeframes.filterNot { it == tf })
        pinnedTimeframes = nextPinned
        prefs.edit().putString("pinned_tfs", nextPinned.joinToString(",")).apply()
        if (timeframe == tf) onTimeframeChange(nextPinned.firstOrNull() ?: "15m")
    }

    val sym = marketKey.substringAfter(":")
    val isStrike = marketKey.substringBefore(":").equals("strike", ignoreCase = true)
    val data = bundle
    val cfg = data?.indicators ?: IndicatorConfigDto()
    // Compute Heikin-Ashi lazily only when CandleStyleMode.HEIKIN_ASHI is selected
    val activeCandles = remember(data, candleStyle) {
        when {
            data == null -> emptyList()
            candleStyle == CandleStyleMode.HEIKIN_ASHI -> data.heikinAshi.ifEmpty { computeHeikinAshi(data.candles) }
            else -> data.candles
        }
    }
    val lastBar = data?.candles?.lastOrNull()
    val decimals = data?.priceDecimals ?: defaultDecimalsForMarket(marketKey)
    val topBarTimeframes = remember(pinnedTimeframes) { sortTimeframesChronologically(pinnedTimeframes) }

    // Off-main-thread TradingView-style VRVP:
    // - Always runs on raw OHLCV candles (never Heikin-Ashi smoothed candles)
    // - Uses strict visible bar centers (round) so offscreen edge bars don't ambush the profile
    // - Instant (0ms) on load/config/data updates; calm 85ms pan/fling settle debounce during rapid scroll
    val rawCandles = data?.candles.orEmpty()
    val vrvpTickSize = data?.tickSize ?: 0.0
    val i0Vis = round(viewport.visStart).toInt().coerceIn(0, max(0, rawCandles.lastIndex))
    val i1Vis = round(viewport.visStart + viewport.visCount).toInt().coerceIn(i0Vis, max(0, rawCandles.lastIndex))
    var dynamicVrvp by remember { mutableStateOf<DynamicVrvpResult?>(null) }
    val lastImmediateVrvpSig = remember { arrayOf<Any?>(null) }
    LaunchedEffect(rawCandles, i0Vis, i1Vis, cfg.vrvp, vrvpTickSize) {
        if (!cfg.vrvp.enabled || rawCandles.isEmpty()) {
            dynamicVrvp = null
            lastImmediateVrvpSig[0] = null
        } else {
            val sig = Triple(rawCandles, cfg.vrvp, vrvpTickSize)
            val needsImmediate = (dynamicVrvp == null) || (lastImmediateVrvpSig[0] != sig)
            lastImmediateVrvpSig[0] = sig
            if (!needsImmediate) {
                delay(85L)
            }
            dynamicVrvp = withContext(Dispatchers.Default) {
                computeDynamicVrvp(rawCandles, i0Vis, i1Vis, cfg.vrvp, vrvpTickSize)
            }
        }
    }

    val priceBounds = viewport.resolvePriceBounds(activeCandles)
    val projection = if (priceBounds != null && plotSize.width > 0 && plotSize.height > 0) {
        ChartProjection(
            plotW = plotSize.width.toFloat(),
            plotH = plotSize.height.toFloat(),
            visStart = viewport.visStart,
            visCount = viewport.visCount,
            pMin = priceBounds.first,
            pMax = priceBounds.second,
            logScale = viewport.logScale,
            candles = activeCandles,
            stepSec = data?.barStepSec ?: 900L,
        )
    } else null

    val plotHeightDp = with(density) { plotSize.height.toDp().value }
    val plotWidthDp = with(density) { plotSize.width.toDp().value }
    val priceTicks = if (projection != null) {
        computePriceAxisTicks(projection, plotHeightDp, decimals, data?.tickSize ?: 0.0)
    } else emptyList()
    val timeTicks = if (projection != null) {
        computeTimeAxisTicks(projection, plotWidthDp)
    } else emptyList()

    val latestMarketKey by rememberUpdatedState(marketKey)
    val latestCandles by rememberUpdatedState(activeCandles)
    val latestPlotSize by rememberUpdatedState(plotSize)
    val latestProjection by rememberUpdatedState(projection)
    val latestDrawings by rememberUpdatedState(localDrawings)
    val latestTool by rememberUpdatedState(activeTool)
    val latestSelectedId by rememberUpdatedState(selectedDrawingId)
    val latestMagnet by rememberUpdatedState(magnetMode)
    val latestPending1 by rememberUpdatedState(pendingAnchor1)
    val latestPending2 by rememberUpdatedState(pendingAnchor2)
    val latestCrosshairIdx by rememberUpdatedState(crosshairIdx)
    val latestStepSec by rememberUpdatedState(data?.barStepSec ?: 900L)
    val latestDraftPreview by rememberUpdatedState(draftPreview)
    val latestBackfill by rememberUpdatedState(backfillOlderHistory)
    val latestShouldBackfill by rememberUpdatedState(::shouldBackfillLeftEdge)

    val gestureBridge = remember(density, haptic, scope, viewport) {
        ChartGestureBridge(
            scope = scope,
            haptic = haptic,
            viewport = viewport,
            gestureActiveRef = gestureActiveRef,
            handleHitRadiusPx = with(density) { 34.dp.toPx() },
            bodyHitRadiusPx = with(density) { 24.dp.toPx() },
            weakMagnetRadiusPx = with(density) { 20.dp.toPx() },
            touchSlopPx = with(density) { 10.dp.toPx() },
            getMarketKey = { latestMarketKey },
            getCandles = { latestCandles },
            getPlotSize = { latestPlotSize },
            getProjection = { latestProjection },
            getDrawings = { latestDrawings },
            getTool = { latestTool },
            getSelectedId = { latestSelectedId },
            getMagnet = { latestMagnet },
            getPending1 = { latestPending1 },
            getPending2 = { latestPending2 },
            getCrosshairIdx = { latestCrosshairIdx },
            getStepSec = { latestStepSec },
            getDraftPreview = { latestDraftPreview },
            onCancelFling = { flingJob?.cancel() },
            onDismissFlyout = { openFlyoutGroup = null },
            onCheckBackfill = { n -> if (latestShouldBackfill(n)) latestBackfill() },
            onSetCrosshair = { idx, price ->
                crosshairIdx = idx
                crosshairPrice = price
            },
            onSetSelectedId = { selectedDrawingId = it },
            onSetTool = { activeTool = it },
            onSetDraftPreview = { draftPreview = it },
            onSetPending1 = { pendingAnchor1 = it },
            onSetPending2 = { pendingAnchor2 = it },
            onRequestTextNote = { pt ->
                pendingTextPoint = pt
                textNoteInput = ""
            },
            onUpdateLocalDrawingLive = { updated ->
                localDrawings = localDrawings.map { if (it.id == updated.id) updated else it }
            },
            onPersistDraggedDrawing = { finalD ->
                pushUndoSnapshot()
                suppressDrawingSyncUntilMs[0] = System.currentTimeMillis() + 6000L
                scope.launch {
                    OmaCoreBridge.saveDrawing(context, finalD)
                    suppressDrawingSyncUntilMs[0] = System.currentTimeMillis() + 2500L
                }
            },
            onCommitNewDrawing = { d, sel -> commitDrawing(d, selectAfter = sel) },
            onStartKineticFling = { velX -> startKineticFling(velX) },
        )
    }

    val oscGestureBridge = remember(gestureBridge) { gestureBridge.asOscillatorBridge() }

    val toolHint = when {
        activeTool == MobileDrawingTool.CHANNEL && pendingAnchor1 != null && pendingAnchor2 != null -> "Tap 3rd point for channel width"
        activeTool == MobileDrawingTool.CHANNEL && pendingAnchor1 != null -> "Tap 2nd point for baseline"
        pendingAnchor1 != null -> "Tap 2nd point to complete ${activeTool.label}"
        activeTool == MobileDrawingTool.BRUSH -> "Drag to draw freehand"
        activeTool != MobileDrawingTool.CURSOR -> "Tap or drag to place ${activeTool.label}"
        else -> null
    }

    BoxWithConstraints(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.bg),
    ) {
        val isWideUnfolded = maxWidth >= 580.dp

        Column(modifier = Modifier.fillMaxSize()) {
            ChartTopToolbar(
                isWideUnfolded = isWideUnfolded,
                marketKey = marketKey,
                symbol = sym,
                isStrike = isStrike,
                timeframe = timeframe,
                topBarTimeframes = topBarTimeframes,
                lastBar = lastBar,
                decimals = decimals,
                candleStyle = candleStyle,
                priceSource = priceSource,
                showTimeframeSheet = showTimeframeSheet,
                showIndicatorsSheet = showIndicatorsSheet,
                showCompactDrawStrip = showCompactDrawStrip,
                activeTool = activeTool,
                palette = palette,
                onOpenSymbolPicker = onOpenSymbolPicker,
                onSelectTimeframe = onTimeframeChange,
                onOpenTimeframeSheet = { showTimeframeSheet = true },
                onCycleCandleStyle = { candleStyle = candleStyle.next() },
                onCyclePriceSource = { priceSource = priceSource.next() },
                onOpenIndicators = {
                    inspectIndicatorId = null
                    showIndicatorsSheet = true
                },
                onToggleCompactDrawStrip = {
                    showCompactDrawStrip = !showCompactDrawStrip
                    if (!showCompactDrawStrip) selectDrawingTool(MobileDrawingTool.CURSOR)
                },
            )

            if (!isWideUnfolded && showCompactDrawStrip) {
                HorizontalDivider(color = palette.border, thickness = 0.5.dp)
                CompactDrawingStrip(
                    activeTool = activeTool,
                    magnetMode = magnetMode,
                    canUndo = undoStack.isNotEmpty(),
                    drawingCount = localDrawings.size,
                    statusHint = toolHint,
                    palette = palette,
                    onSelectTool = ::selectDrawingTool,
                    onCycleMagnet = { magnetMode = magnetMode.next() },
                    onUndo = ::undoLastDrawingChange,
                    onClearAll = ::clearMarketDrawings,
                )
            }

            HorizontalDivider(color = palette.border, thickness = 0.5.dp)

            val selectedDrawing = localDrawings.firstOrNull { it.id == selectedDrawingId }

            Row(modifier = Modifier.fillMaxWidth().weight(1f)) {
                if (isWideUnfolded) {
                    AdaptiveGroupedDrawingRail(
                        activeTool = activeTool,
                        openFlyoutGroup = openFlyoutGroup,
                        magnetMode = magnetMode,
                        canUndo = undoStack.isNotEmpty(),
                        drawingCount = localDrawings.size,
                        palette = palette,
                        onSelectTool = ::selectDrawingTool,
                        onToggleFlyout = { openFlyoutGroup = it },
                        onCycleMagnet = { magnetMode = magnetMode.next() },
                        onUndo = ::undoLastDrawingChange,
                        onClearAll = ::clearMarketDrawings,
                    )
                    Box(Modifier.width(0.5.dp).fillMaxHeight().background(palette.border))
                }

                Box(modifier = Modifier.weight(1f).fillMaxHeight()) {
                    if (loading && activeCandles.isEmpty()) {
                        CircularProgressIndicator(modifier = Modifier.align(Alignment.Center), color = palette.accent)
                    } else if (data != null && activeCandles.isNotEmpty()) {
                        val oscCount = cfg.activeOscillatorCount()
                        val mainWeight = when (oscCount) {
                            0 -> 1.0f
                            1 -> 0.70f
                            2 -> 0.56f
                            else -> 0.45f
                        }
                        val oscWeight = if (oscCount > 0) (1.0f - mainWeight) / oscCount else 0f

                        Column(modifier = Modifier.fillMaxSize()) {
                            Box(modifier = Modifier.fillMaxWidth().weight(mainWeight)) {
                                Row(modifier = Modifier.fillMaxSize()) {
                                    Box(
                                        modifier = Modifier
                                            .weight(1f)
                                            .fillMaxHeight()
                                            .clipToBounds()
                                            .onSizeChanged { newSz ->
                                                val oldW = plotSize.width.toFloat()
                                                val newW = newSz.width.toFloat()
                                                if (oldW > 1f && newW > 1f && oldW != newW) {
                                                    viewport.onContainerWidthChanged(oldW, newW, latestCandles.size)
                                                }
                                                plotSize = newSz
                                            },
                                    ) {
                                        Canvas(
                                            modifier = Modifier
                                                .fillMaxSize()
                                                .chartCanvasGestures(gestureBridge),
                                        ) {
                                            if (projection != null) {
                                                drawMainPricePane(
                                                    cache = drawCache,
                                                    bundle = data,
                                                    candles = activeCandles,
                                                    proj = projection,
                                                    priceTicks = priceTicks,
                                                    timeTicks = timeTicks,
                                                    vrvp = dynamicVrvp,
                                                    candleStyle = candleStyle,
                                                    palette = palette,
                                                    drawings = localDrawings,
                                                    selectedDrawingId = selectedDrawingId,
                                                    draftPreview = draftPreview,
                                                    crosshairIdx = crosshairIdx,
                                                    crosshairPrice = crosshairPrice,
                                                    decimals = decimals,
                                                )
                                            }
                                        }

                                        ChartLegendOverlay(
                                            symbol = sym,
                                            timeframe = timeframe,
                                            isWideUnfolded = isWideUnfolded,
                                            data = data,
                                            activeCandles = activeCandles,
                                            lastBar = lastBar,
                                            crosshairIdx = crosshairIdx,
                                            dynamicVrvp = dynamicVrvp,
                                            loadingHistory = loadingHistory,
                                            decimals = decimals,
                                            palette = palette,
                                            onInspectIndicator = { id ->
                                                inspectIndicatorId = id
                                                showIndicatorsSheet = true
                                            },
                                            modifier = Modifier.align(Alignment.TopStart),
                                        )

                                        val flyGroup = openFlyoutGroup
                                        if (isWideUnfolded && flyGroup != null) {
                                            DrawingToolFlyoutMenu(
                                                group = flyGroup,
                                                activeTool = activeTool,
                                                palette = palette,
                                                onSelect = { chosen ->
                                                    selectDrawingTool(chosen)
                                                    openFlyoutGroup = null
                                                },
                                                modifier = Modifier
                                                    .align(Alignment.TopStart)
                                                    .padding(start = 6.dp, top = 46.dp),
                                            )
                                        }

                                        if (isWideUnfolded && toolHint != null && flyGroup == null) {
                                            val hintShape = RoundedCornerShape(999.dp)
                                            Row(
                                                modifier = Modifier
                                                    .align(Alignment.TopCenter)
                                                    .padding(top = 8.dp)
                                                    .shadow(6.dp, hintShape)
                                                    .clip(hintShape)
                                                    .background(palette.surfaceElevated.copy(alpha = 0.94f))
                                                    .border(0.75.dp, palette.accent.copy(alpha = 0.55f), hintShape)
                                                    .padding(start = 12.dp, end = 6.dp, top = 5.dp, bottom = 5.dp),
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                            ) {
                                                Text(
                                                    text = toolHint,
                                                    color = palette.accent,
                                                    fontSize = 12.5.sp,
                                                    fontWeight = FontWeight.SemiBold,
                                                )
                                                Box(
                                                    modifier = Modifier
                                                        .size(22.dp)
                                                        .clip(RoundedCornerShape(999.dp))
                                                        .clickable { selectDrawingTool(MobileDrawingTool.CURSOR) },
                                                    contentAlignment = Alignment.Center,
                                                ) {
                                                    Icon(
                                                        imageVector = Icons.Outlined.Close,
                                                        contentDescription = "Cancel tool",
                                                        tint = palette.textMuted,
                                                        modifier = Modifier.size(14.dp),
                                                    )
                                                }
                                            }
                                        }
                                    }

                                    ChartPriceYAxis(
                                        viewport = viewport,
                                        projection = projection,
                                        priceTicks = priceTicks,
                                        activeCandles = activeCandles,
                                        lastBar = lastBar,
                                        drawings = localDrawings,
                                        selectedDrawingId = selectedDrawingId,
                                        draftPreview = draftPreview,
                                        dynamicVrvp = dynamicVrvp,
                                        showVrvpPoc = cfg.vrvp.enabled && cfg.vrvp.showPoc,
                                        showCountdown = cfg.showCountdown,
                                        timeframe = timeframe,
                                        crosshairPrice = crosshairPrice,
                                        plotSize = plotSize,
                                        decimals = decimals,
                                        palette = palette,
                                        drawCache = drawCache,
                                        gestureActiveRef = gestureActiveRef,
                                    )
                                }

                                if (selectedDrawing != null) {
                                    val drwAlarmCount = data.alerts.count {
                                        it.isArmed() && it.targetDrawingId() == selectedDrawing.id
                                    }
                                    FloatingDrawingEditBar(
                                        drawing = selectedDrawing,
                                        armedAlertCount = drwAlarmCount,
                                        palette = palette,
                                        onColorChangeLive = { hex ->
                                            commitDrawing(
                                                drawing = selectedDrawing.copy(color = hex),
                                                selectAfter = true,
                                                recordUndo = false,
                                                debounceMs = 150L,
                                            )
                                        },
                                        onColorCommit = {
                                            localDrawings.firstOrNull { it.id == selectedDrawing.id }?.let { latest ->
                                                commitDrawing(latest, selectAfter = true, recordUndo = false, debounceMs = 0L)
                                            }
                                        },
                                        onUpdate = { updated ->
                                            commitDrawing(updated, selectAfter = true, recordUndo = true, debounceMs = 0L)
                                        },
                                        onSetAlarm = {
                                            alarmSeed = AlarmSheetSeed(
                                                targetTab = MobileAlarmTargetTab.DRAWING,
                                                drawingId = selectedDrawing.id,
                                                openTab = 0,
                                            )
                                            showAlertsSheet = true
                                        },
                                        onDelete = { deleteSelectedDrawing(selectedDrawing.id) },
                                        onClose = { selectedDrawingId = null },
                                        modifier = Modifier
                                            .align(Alignment.BottomCenter)
                                            .padding(horizontal = 6.dp, vertical = 8.dp),
                                    )
                                }
                            }

                            if (oscCount > 0) {
                                OscillatorPanesHost(
                                    data = data,
                                    cfg = cfg,
                                    viewport = viewport,
                                    crosshairIdx = crosshairIdx,
                                    oscWeight = oscWeight,
                                    decimals = decimals,
                                    palette = palette,
                                    drawCache = drawCache,
                                    gestureBridge = oscGestureBridge,
                                    onInspectIndicator = { id ->
                                        inspectIndicatorId = id
                                        showIndicatorsSheet = true
                                    },
                                    onUpdateConfig = ::updateIndicatorConfig,
                                )
                            }

                            HorizontalDivider(color = palette.border, thickness = 0.5.dp)
                            ChartTimeXAxisRow(
                                viewport = viewport,
                                projection = projection,
                                timeTicks = timeTicks,
                                activeCandles = activeCandles,
                                crosshairIdx = crosshairIdx,
                                plotSize = plotSize,
                                palette = palette,
                                drawCache = drawCache,
                                gestureActiveRef = gestureActiveRef,
                                onCancelFling = { flingJob?.cancel() },
                                onCheckBackfill = { n -> if (latestShouldBackfill(n)) latestBackfill() },
                            )
                        }
                    } else {
                        Column(
                            modifier = Modifier
                                .align(Alignment.Center)
                                .padding(24.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Text(
                                text = "Unable to load $sym ($timeframe)",
                                color = palette.text,
                                fontSize = 15.5.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                            Text(
                                text = "Check your connection or try another interval.",
                                color = palette.textMuted,
                                fontSize = 13.sp,
                            )
                            SmallPillChip("Retry", true, palette) { reloadNonce++ }
                        }
                    }
                }
            }
        }

        if (showIndicatorsSheet) {
            FullIndicatorsSheet(
                config = cfg,
                initialInspectId = inspectIndicatorId,
                palette = palette,
                onChangeConfig = ::updateIndicatorConfig,
                onAddIndicatorAlarm = { kind ->
                    showIndicatorsSheet = false
                    alarmSeed = AlarmSheetSeed(
                        targetTab = MobileAlarmTargetTab.INDICATOR,
                        indicatorKind = kind,
                        openTab = 0,
                    )
                    showAlertsSheet = true
                },
                onDismiss = { showIndicatorsSheet = false },
            )
        }

        if (showAlertsSheet) {
            AlarmsSheet(
                marketKey = marketKey,
                timeframe = timeframe,
                currentPrice = lastBar?.close ?: 0.0,
                decimals = decimals,
                drawings = localDrawings,
                indicators = cfg,
                alerts = data?.alerts.orEmpty(),
                alertLogs = data?.alertLogs.orEmpty(),
                seed = alarmSeed,
                palette = palette,
                onSaveAlert = { alert ->
                    scope.launch {
                        OmaCoreBridge.saveAlert(context, alert)
                        reloadFromLocalCache()
                    }
                },
                onTogglePause = { alert ->
                    val nextActive = !alert.isArmed()
                    val updated = alert.copy(
                        status = if (nextActive) "active" else "paused",
                        enabled = nextActive,
                        triggeredAt = if (nextActive) null else alert.triggeredAt,
                        updatedAt = System.currentTimeMillis() / 1000L,
                    )
                    scope.launch {
                        OmaCoreBridge.saveAlert(context, updated)
                        reloadFromLocalCache()
                    }
                },
                onDeleteAlert = { alert ->
                    scope.launch {
                        OmaCoreBridge.removeAlert(context, alert.id)
                        reloadFromLocalCache()
                    }
                },
                onClearLogs = {
                    scope.launch {
                        OmaCoreBridge.clearAllAlertLogs(context)
                        reloadFromLocalCache()
                    }
                },
                onDismiss = { showAlertsSheet = false },
            )
        }

        if (showTimeframeSheet) {
            TimeframePickerSheet(
                activeTimeframe = timeframe,
                pinnedTimeframes = pinnedTimeframes,
                customTimeframes = customTimeframes,
                palette = palette,
                onSelectTimeframe = onTimeframeChange,
                onTogglePin = ::togglePinTimeframe,
                onAddCustom = ::addCustomTimeframe,
                onDeleteCustom = ::deleteCustomTimeframe,
                onDismiss = { showTimeframeSheet = false },
            )
        }

        if (pendingTextPoint != null) {
            AlertDialog(
                onDismissRequest = { pendingTextPoint = null },
                containerColor = palette.surface,
                titleContentColor = palette.text,
                title = { Text("Add Chart Note", fontWeight = FontWeight.SemiBold, fontSize = 15.5.sp) },
                text = {
                    OutlinedTextField(
                        value = textNoteInput,
                        onValueChange = { textNoteInput = it },
                        singleLine = true,
                        placeholder = { Text("Breakout zone, support, liquidity…", color = palette.textMuted) },
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedBorderColor = palette.accent,
                            unfocusedBorderColor = palette.border,
                            focusedTextColor = palette.text,
                            unfocusedTextColor = palette.text,
                        ),
                    )
                },
                confirmButton = {
                    TextButton(
                        onClick = {
                            val pt = pendingTextPoint ?: return@TextButton
                            val d = createDrawing(
                                MobileDrawingTool.TEXT,
                                marketKey,
                                pt,
                                textNote = textNoteInput.trim().ifBlank { "Note" },
                                stepSec = latestStepSec,
                            )
                            commitDrawing(d)
                            pendingTextPoint = null
                            activeTool = MobileDrawingTool.CURSOR
                        },
                    ) { Text("Place", color = palette.accent, fontWeight = FontWeight.SemiBold) }
                },
                dismissButton = {
                    TextButton(onClick = { pendingTextPoint = null }) { Text("Cancel", color = palette.textMuted) }
                },
            )
        }
    }
}
