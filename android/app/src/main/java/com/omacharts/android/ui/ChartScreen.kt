package com.omacharts.android.ui

import android.content.Context
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CandlestickChart
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.DarkMode
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.material.icons.outlined.LightMode
import androidx.compose.material.icons.outlined.NotificationsNone
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerId
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.ALL_STANDARD_TIMEFRAMES
import com.omacharts.android.data.CandleStyleMode
import com.omacharts.android.data.ChartBundleDto
import com.omacharts.android.data.ChartPt
import com.omacharts.android.data.DEFAULT_PINNED_TIMEFRAMES
import com.omacharts.android.data.DrawingDto
import com.omacharts.android.data.HandleKind
import com.omacharts.android.data.IndicatorConfigDto
import com.omacharts.android.data.MagnetMode
import com.omacharts.android.data.MobileDrawingTool
import com.omacharts.android.data.PriceAlertDto
import com.omacharts.android.data.StrikePriceSource
import com.omacharts.android.data.applyMagnetSnap
import com.omacharts.android.data.computeDynamicVrvp
import com.omacharts.android.data.createDrawing
import com.omacharts.android.data.formatAxisTime
import com.omacharts.android.data.formatBarTimestamp
import com.omacharts.android.data.formatCountdown
import com.omacharts.android.data.formatPrice
import com.omacharts.android.data.formatSignedPct
import com.omacharts.android.data.hitTestDrawings
import com.omacharts.android.data.remainingCandleCloseSec
import com.omacharts.android.data.sortTimeframesChronologically
import com.omacharts.android.data.translateDrawing
import com.omacharts.android.data.updateDrawingHandle
import com.omacharts.android.nativebridge.OmaCoreBridge
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.roundToInt

private val Y_AXIS_WIDTH = 80.dp
private val X_AXIS_HEIGHT = 32.dp

@Composable
fun ChartScreen(
    marketKey: String,
    timeframe: String,
    palette: OmaPalette,
    onTimeframeChange: (String) -> Unit,
    onOpenSymbolPicker: () -> Unit,
    onCycleTheme: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val haptic = LocalHapticFeedback.current
    val density = LocalDensity.current
    val prefs = remember { context.getSharedPreferences("omacharts_prefs", Context.MODE_PRIVATE) }

    var bundle by remember { mutableStateOf<ChartBundleDto?>(null) }
    var loading by remember { mutableStateOf(true) }
    var loadingHistory by remember { mutableStateOf(false) }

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

    var localDrawings by remember { mutableStateOf<List<DrawingDto>>(emptyList()) }
    var undoStack by remember { mutableStateOf<List<List<DrawingDto>>>(emptyList()) }
    var activeTool by remember { mutableStateOf(MobileDrawingTool.CURSOR) }
    var selectedDrawingId by remember { mutableStateOf<String?>(null) }
    var openEditPopover by remember(selectedDrawingId) { mutableStateOf(EditBarPopover.NONE) }
    var saveDrawingJob by remember { mutableStateOf<Job?>(null) }
    val suppressDrawingSyncUntilMs = remember { LongArray(1) }
    var draftPreview by remember { mutableStateOf<DrawingDraftPreview?>(null) }
    var pendingAnchor1 by remember { mutableStateOf<ChartPt?>(null) }
    var pendingAnchor2 by remember { mutableStateOf<ChartPt?>(null) }
    var pendingTextPoint by remember { mutableStateOf<ChartPt?>(null) }
    var textNoteInput by remember { mutableStateOf("") }

    val viewport = remember { ChartViewportState() }
    var flingJob by remember { mutableStateOf<Job?>(null) }
    var plotSize by remember { mutableStateOf(IntSize.Zero) }
    val gestureActiveRef = remember { BooleanArray(1) }
    var historyExhausted by remember(marketKey, timeframe, priceSource) { mutableStateOf(false) }
    val backfillRetryAtMs = remember(marketKey, timeframe, priceSource) { LongArray(1) }
    val activeSessionKey by rememberUpdatedState("$marketKey|$timeframe|${priceSource.param}")

    var crosshairIdx by remember { mutableStateOf<Int?>(null) }
    var crosshairPrice by remember { mutableStateOf<Double?>(null) }

    var nowSec by remember { mutableLongStateOf(System.currentTimeMillis() / 1000L) }
    LaunchedEffect(Unit) {
        while (true) {
            nowSec = System.currentTimeMillis() / 1000L
            delay(1000L)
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
        // Never allow a background refresh to shrink loaded historical depth!
        if (!resetViewport && prevCount > 0 && fetched.candles.size < prevCount) return

        bundle = fetched
        if (fetched.triggeredAlerts.isNotEmpty()) {
            AlertNotificationHelper.showTriggeredAlarms(context, fetched.triggeredAlerts)
        }
        // Never overwrite localDrawings during active editing, dragging, or recent local mutations!
        val editingDrawings = draftPreview != null ||
            selectedDrawingId != null ||
            System.currentTimeMillis() < suppressDrawingSyncUntilMs[0]
        if (!editingDrawings) {
            localDrawings = fetched.drawings
        }
        val nextCount = fetched.candles.size
        if (resetViewport || prevCount == 0) {
            viewport.fitToLatest(nextCount)
            return
        }

        // Always adjust visStart whenever earlier candles were prepended so viewport stays pixel-locked!
        var prepended = 0
        if (prevFirstTime != null) {
            val newFirstIdx = fetched.candles.indexOfFirst { it.time >= prevFirstTime }
            if (newFirstIdx > 0) {
                prepended = newFirstIdx
                viewport.visStart += newFirstIdx.toDouble()
            }
        }
        // Only follow new live bars at the right edge if user was already anchored near latest bar
        val appendedRight = if (prevLastTime != null) {
            val prevLastNewIdx = fetched.candles.indexOfLast { it.time <= prevLastTime }
            if (prevLastNewIdx >= 0) (nextCount - 1 - prevLastNewIdx).coerceAtLeast(0) else 0
        } else 0
        if (appendedRight > 0 && viewport.visStart + viewport.visCount >= (prevCount + prepended) - 2.5) {
            viewport.visStart += appendedRight.toDouble()
        }
        viewport.clampHorizontal(nextCount)

        if (prependMode) {
            if (prepended == 0) {
                historyExhausted = true
            } else if (shouldBackfillLeftEdge(nextCount)) {
                // Keep chaining seamlessly until the entire visible viewport has real history!
                backfillOlderHistory()
            }
        }
    }

    fun reloadNow(resetViewport: Boolean = false) {
        val sess = activeSessionKey
        scope.launch {
            if (resetViewport) loading = true
            val fetched = OmaCoreBridge.loadChartBundle(context, marketKey, timeframe, priceSource.param, if (resetViewport) 0L else -1L)
            applyFetchedBundle(fetched, resetViewport = resetViewport, sessionKey = sess)
            loading = false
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
                        // Transient network failure: allow retry after brief backoff rather than permanent lock-out
                        backfillRetryAtMs[0] = System.currentTimeMillis() + 2500L
                    } else {
                        applyFetchedBundle(fetched, resetViewport = false, prependMode = true, sessionKey = sess)
                    }
                }
            }
        }
    }

    LaunchedEffect(marketKey, timeframe, priceSource) {
        val sess = "$marketKey|$timeframe|${priceSource.param}"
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
        loading = true
        val initial = OmaCoreBridge.loadChartBundle(context, marketKey, timeframe, priceSource.param, 0L)
        applyFetchedBundle(initial, resetViewport = true, sessionKey = sess)
        loading = false

        while (true) {
            delay(4000L)
            // Never interrupt active pinch/drag gestures or deep history backfills!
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
            val fetched = OmaCoreBridge.loadChartBundle(context, marketKey, timeframe, priceSource.param, -1L)
            applyFetchedBundle(fetched, resetViewport = false, sessionKey = sess)
        }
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

    val sym = marketKey.substringAfter(":")
    val prov = marketKey.substringBefore(":").uppercase()
    val isStrike = prov == "STRIKE"
    val data = bundle
    val cfg = data?.indicators ?: IndicatorConfigDto()
    val activeCandles = remember(data, candleStyle) {
        if (data == null) emptyList()
        else if (candleStyle == CandleStyleMode.HEIKIN_ASHI && data.heikinAshi.isNotEmpty()) data.heikinAshi
        else data.candles
    }
    val lastBar = data?.candles?.lastOrNull()
    val decimals = data?.priceDecimals ?: when {
        sym.startsWith("NIGHT") -> 5
        sym.startsWith("ADA") -> 4
        else -> 2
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
        if (tf in pinnedTimeframes) {
            savePinnedTimeframes(pinnedTimeframes.filterNot { it == tf })
        } else {
            savePinnedTimeframes(pinnedTimeframes + tf)
        }
    }

    fun addCustomTimeframe(tf: String) {
        if (tf !in ALL_STANDARD_TIMEFRAMES) {
            saveCustomTimeframes(customTimeframes + tf)
        }
        if (tf !in pinnedTimeframes) {
            savePinnedTimeframes(pinnedTimeframes + tf)
        }
        onTimeframeChange(tf)
        showTimeframeSheet = false
    }

    fun deleteCustomTimeframe(tf: String) {
        saveCustomTimeframes(customTimeframes.filterNot { it == tf })
        val nextPinned = sortTimeframesChronologically(pinnedTimeframes.filterNot { it == tf })
        pinnedTimeframes = nextPinned
        prefs.edit().putString("pinned_tfs", nextPinned.joinToString(",")).apply()
        if (timeframe == tf) {
            onTimeframeChange(nextPinned.firstOrNull() ?: "15m")
        }
    }

    val countdownText = formatCountdown(remainingCandleCloseSec(nowSec, timeframe))
    val topBarTimeframes = remember(pinnedTimeframes) {
        sortTimeframesChronologically(pinnedTimeframes)
    }

    val i0Vis = floor(viewport.visStart).toInt().coerceIn(0, max(0, activeCandles.lastIndex))
    val i1Vis = ceil(viewport.visStart + viewport.visCount).toInt().coerceIn(i0Vis, max(0, activeCandles.lastIndex))
    val dynamicVrvp = remember(activeCandles, i0Vis, i1Vis, cfg.vrvp) {
        computeDynamicVrvp(activeCandles, i0Vis, i1Vis, cfg.vrvp)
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
        computePriceAxisTicks(
            proj = projection,
            plotHeightDp = plotHeightDp,
            decimals = decimals,
            tickSize = data?.tickSize ?: 0.0,
        )
    } else emptyList()
    val timeTicks = if (projection != null) {
        computeTimeAxisTicks(
            proj = projection,
            plotWidthDp = plotWidthDp,
        )
    } else emptyList()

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
    val latestBackfill by rememberUpdatedState(backfillOlderHistory)
    val latestShouldBackfill by rememberUpdatedState(::shouldBackfillLeftEdge)

    val handleHitRadiusPx = with(density) { 34.dp.toPx() }
    val bodyHitRadiusPx = with(density) { 24.dp.toPx() }
    val weakMagnetRadiusPx = with(density) { 20.dp.toPx() }
    val touchSlopPx = with(density) { 10.dp.toPx() }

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
            // ==================== PRO TRADINGVIEW FLAT TOP BAR ====================
            if (isWideUnfolded) {
                // SINGLE UNIFIED 52dp BAR ON UNFOLDED Z FOLD / TABLET (ZERO BOX-SOUP!)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(52.dp)
                        .background(palette.surface)
                        .padding(horizontal = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    // Symbol selector with authentic Asset Brand Logo
                    Row(
                        modifier = Modifier
                            .clip(RoundedCornerShape(6.dp))
                            .clickable(onClick = onOpenSymbolPicker)
                            .padding(horizontal = 8.dp, vertical = 7.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        AssetLogo(symbolOrKey = marketKey, size = 26.dp)
                        Text(
                            text = sym,
                            color = palette.text,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                        )
                        Icon(
                            imageVector = Icons.Outlined.KeyboardArrowDown,
                            contentDescription = "Change symbol",
                            tint = palette.textMuted,
                            modifier = Modifier.size(20.dp),
                        )
                    }

                    ToolbarHairline(palette)

                    // Scrollable flat starred timeframes (strictly chronological) + Interval Picker trigger
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .horizontalScroll(rememberScrollState()),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        topBarTimeframes.forEach { tf ->
                            FlatTimeframeTab(tf, tf == timeframe, palette) { onTimeframeChange(tf) }
                        }
                        TimeframeMenuTrigger(
                            activeTimeframe = timeframe,
                            activeIsPinned = timeframe in topBarTimeframes,
                            open = showTimeframeSheet,
                            palette = palette,
                            onClick = { showTimeframeSheet = true },
                        )
                    }

                    ToolbarHairline(palette)

                    // Candle style icon button
                    ToolbarIconButton(
                        active = candleStyle != CandleStyleMode.CANDLES,
                        palette = palette,
                        onClick = { candleStyle = candleStyle.next() },
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.CandlestickChart,
                            contentDescription = candleStyle.label,
                            tint = if (candleStyle != CandleStyleMode.CANDLES) palette.accent else palette.textMuted,
                            modifier = Modifier.size(23.dp),
                        )
                    }

                    // Indicators (fx) borderless button
                    Row(
                        modifier = Modifier
                            .clip(RoundedCornerShape(6.dp))
                            .background(if (showIndicatorsSheet) palette.accentSoft else Color.Transparent)
                            .clickable {
                                inspectIndicatorId = null
                                showIndicatorsSheet = true
                            }
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                    ) {
                        Text(
                            text = "fx",
                            color = if (showIndicatorsSheet) palette.accent else palette.text,
                            fontFamily = FontFamily.Serif,
                            fontStyle = FontStyle.Italic,
                            fontWeight = FontWeight.Bold,
                            fontSize = 17.sp,
                        )
                        Text(
                            text = "Indicators",
                            color = if (showIndicatorsSheet) palette.accent else palette.textMuted,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }

                    if (isStrike) {
                        FlatTextAction(
                            label = priceSource.label,
                            active = priceSource != StrikePriceSource.MARK,
                            palette = palette,
                            onClick = { priceSource = priceSource.next() },
                        )
                    }

                    ToolbarHairline(palette)

                    // Monochrome vector Alerts button (zero emoji!)
                    ToolbarIconButton(
                        active = showAlertsSheet || data?.alerts?.any { it.isArmed() } == true,
                        palette = palette,
                        onClick = {
                            alarmSeed = AlarmSheetSeed(
                                openTab = if (data?.alerts?.any { it.isArmed() } == true) 1 else 0,
                            )
                            showAlertsSheet = true
                        },
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.NotificationsNone,
                            contentDescription = "Alarms",
                            tint = if (showAlertsSheet || data?.alerts?.any { it.isArmed() } == true) palette.accent else palette.textMuted,
                            modifier = Modifier.size(23.dp),
                        )
                    }

                    // Monochrome Theme icon button
                    ToolbarIconButton(active = false, palette = palette, onClick = onCycleTheme) {
                        Icon(
                            imageVector = if (palette.isLight) Icons.Outlined.LightMode else Icons.Outlined.DarkMode,
                            contentDescription = "Theme",
                            tint = palette.textMuted,
                            modifier = Modifier.size(22.dp),
                        )
                    }
                }
            } else {
                // NARROW COVER SCREEN (360dp): TWO AIRY BORDERLESS ROWS
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(56.dp)
                        .background(palette.surface)
                        .padding(horizontal = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(6.dp))
                            .clickable(onClick = onOpenSymbolPicker)
                            .padding(horizontal = 4.dp, vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        AssetLogo(symbolOrKey = marketKey, size = 28.dp)
                        Column(modifier = Modifier.weight(1f, fill = false)) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(
                                    text = sym,
                                    color = palette.text,
                                    fontSize = 16.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Icon(
                                    imageVector = Icons.Outlined.KeyboardArrowDown,
                                    contentDescription = null,
                                    tint = palette.textMuted,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                            if (lastBar != null) {
                                val up = lastBar.close >= lastBar.open
                                val pct = if (lastBar.open > 0.0) ((lastBar.close - lastBar.open) / lastBar.open) * 100.0 else 0.0
                                Text(
                                    text = "${formatPrice(lastBar.close, decimals)}  ${formatSignedPct(pct)}",
                                    color = if (up) palette.up else palette.down,
                                    fontFamily = FontFamily.Monospace,
                                    fontSize = 12.5.sp,
                                    fontWeight = FontWeight.Medium,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }

                    // Flat icon-only action strip (zero box borders, zero emojis!)
                    ToolbarIconButton(
                        active = showIndicatorsSheet,
                        palette = palette,
                        sizeDp = 40.dp,
                        onClick = {
                            inspectIndicatorId = null
                            showIndicatorsSheet = true
                        },
                    ) {
                        Text(
                            text = "fx",
                            color = if (showIndicatorsSheet) palette.accent else palette.text,
                            fontFamily = FontFamily.Serif,
                            fontStyle = FontStyle.Italic,
                            fontWeight = FontWeight.Bold,
                            fontSize = 18.sp,
                        )
                    }

                    ToolbarIconButton(
                        active = showCompactDrawStrip || activeTool != MobileDrawingTool.CURSOR,
                        palette = palette,
                        sizeDp = 40.dp,
                        onClick = {
                            showCompactDrawStrip = !showCompactDrawStrip
                            if (!showCompactDrawStrip) {
                                activeTool = MobileDrawingTool.CURSOR
                                pendingAnchor1 = null
                                pendingAnchor2 = null
                                draftPreview = null
                            }
                        },
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.Edit,
                            contentDescription = "Draw",
                            tint = if (showCompactDrawStrip || activeTool != MobileDrawingTool.CURSOR) palette.accent else palette.textMuted,
                            modifier = Modifier.size(23.dp),
                        )
                    }

                    ToolbarIconButton(
                        active = showAlertsSheet || data?.alerts?.any { it.isArmed() } == true,
                        palette = palette,
                        sizeDp = 40.dp,
                        onClick = {
                            alarmSeed = AlarmSheetSeed(
                                openTab = if (data?.alerts?.any { it.isArmed() } == true) 1 else 0,
                            )
                            showAlertsSheet = true
                        },
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.NotificationsNone,
                            contentDescription = "Alarms",
                            tint = if (showAlertsSheet || data?.alerts?.any { it.isArmed() } == true) palette.accent else palette.textMuted,
                            modifier = Modifier.size(23.dp),
                        )
                    }

                    ToolbarIconButton(false, palette, sizeDp = 40.dp, onClick = onCycleTheme) {
                        Icon(
                            imageVector = if (palette.isLight) Icons.Outlined.LightMode else Icons.Outlined.DarkMode,
                            contentDescription = "Theme",
                            tint = palette.textMuted,
                            modifier = Modifier.size(22.dp),
                        )
                    }
                }

                HorizontalDivider(color = palette.border, thickness = 0.5.dp)

                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(40.dp)
                        .background(palette.surface)
                        .horizontalScroll(rememberScrollState())
                        .padding(horizontal = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    topBarTimeframes.forEach { tf ->
                        FlatTimeframeTab(tf, tf == timeframe, palette) { onTimeframeChange(tf) }
                    }
                    TimeframeMenuTrigger(
                        activeTimeframe = timeframe,
                        activeIsPinned = timeframe in topBarTimeframes,
                        open = showTimeframeSheet,
                        palette = palette,
                        onClick = { showTimeframeSheet = true },
                    )
                    ToolbarHairline(palette)
                    FlatTextAction(candleStyle.shortLabel, candleStyle != CandleStyleMode.CANDLES, palette) {
                        candleStyle = candleStyle.next()
                    }
                    if (isStrike) {
                        FlatTextAction(priceSource.label, priceSource != StrikePriceSource.MARK, palette) {
                            priceSource = priceSource.next()
                        }
                    }
                }
            }

            if (!isWideUnfolded && showCompactDrawStrip) {
                HorizontalDivider(color = palette.border, thickness = 0.5.dp)
                CompactDrawingStrip(
                    activeTool = activeTool,
                    magnetMode = magnetMode,
                    canUndo = undoStack.isNotEmpty(),
                    drawingCount = localDrawings.size,
                    statusHint = toolHint,
                    palette = palette,
                    onSelectTool = { tool ->
                        activeTool = tool
                        pendingAnchor1 = null
                        pendingAnchor2 = null
                        draftPreview = null
                        if (tool != MobileDrawingTool.CURSOR) {
                            selectedDrawingId = null
                            crosshairIdx = null
                        }
                    },
                    onCycleMagnet = { magnetMode = magnetMode.next() },
                    onUndo = { undoLastDrawingChange() },
                    onClearAll = {
                        pushUndoSnapshot()
                        suppressDrawingSyncUntilMs[0] = System.currentTimeMillis() + 6000L
                        localDrawings = emptyList()
                        selectedDrawingId = null
                        scope.launch { OmaCoreBridge.clearAllDrawings(context, marketKey) }
                    },
                )
            }

            HorizontalDivider(color = palette.border, thickness = 0.5.dp)

            val selectedDrawing = localDrawings.firstOrNull { it.id == selectedDrawingId }

            // ==================== MAIN BODY: GROUPED RAIL + CHART + AXES ====================
            Box(modifier = Modifier.fillMaxWidth().weight(1f)) {
                Row(modifier = Modifier.fillMaxSize()) {
                if (isWideUnfolded) {
                    AdaptiveGroupedDrawingRail(
                        activeTool = activeTool,
                        openFlyoutGroup = openFlyoutGroup,
                        magnetMode = magnetMode,
                        canUndo = undoStack.isNotEmpty(),
                        drawingCount = localDrawings.size,
                        palette = palette,
                        onSelectTool = { tool ->
                            activeTool = tool
                            pendingAnchor1 = null
                            pendingAnchor2 = null
                            draftPreview = null
                            if (tool != MobileDrawingTool.CURSOR) {
                                selectedDrawingId = null
                                crosshairIdx = null
                            }
                        },
                        onToggleFlyout = { openFlyoutGroup = it },
                        onCycleMagnet = { magnetMode = magnetMode.next() },
                        onUndo = { undoLastDrawingChange() },
                        onClearAll = {
                            pushUndoSnapshot()
                            suppressDrawingSyncUntilMs[0] = System.currentTimeMillis() + 6000L
                            localDrawings = emptyList()
                            selectedDrawingId = null
                            scope.launch { OmaCoreBridge.clearAllDrawings(context, marketKey) }
                        },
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
                            // ---------- MAIN PRICE PANE + RIGHT PRICE Y-AXIS ----------
                            Row(modifier = Modifier.fillMaxWidth().weight(mainWeight)) {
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
                                            .pointerInput(Unit) {
                                            var lastTapMs = 0L
                                            var lastTapPos = Offset.Zero

                                            awaitEachGesture {
                                                val down = awaitFirstDown(requireUnconsumed = false)
                                                flingJob?.cancel()
                                                openFlyoutGroup = null
                                                gestureActiveRef[0] = true

                                                val downPos = down.position
                                                val downTimeMs = System.currentTimeMillis()
                                                val proj = latestProjection ?: run {
                                                    gestureActiveRef[0] = false
                                                    return@awaitEachGesture
                                                }
                                                val candlesAtDown = latestCandles
                                                val tool = latestTool
                                                val drawings = latestDrawings
                                                val selId = latestSelectedId

                                                var movedBeyondSlop = false
                                                var hadMultiTouch = false
                                                var inPinchNow = false
                                                var isCrosshairScrub = false

                                                // Pointer-ID locked baseline state for zero-glitch 2-finger pinch + centroid pan
                                                var pinchIdA: PointerId? = null
                                                var pinchIdB: PointerId? = null
                                                var pinchStartSpan = 1f
                                                var pinchStartVisStart = viewport.visStart
                                                var pinchStartVisCount = viewport.visCount
                                                var pinchFirstBarTime = candlesAtDown.firstOrNull()?.time ?: 0L
                                                var pinchStartAnchorFracX = 0.5
                                                var pinchStartCentroidY = downPos.y
                                                var pinchStartPMin = 0.0
                                                var pinchStartPMax = 1.0

                                                // Baseline state for exact 1:1 single-finger pan (re-anchored cleanly on 2->1 lift!)
                                                var panStartPos = downPos
                                                var panStartVisStart = viewport.visStart
                                                var panFirstBarTime = candlesAtDown.firstOrNull()?.time ?: 0L
                                                var panStartBounds = viewport.resolvePriceBounds(candlesAtDown)
                                                var prevSinglePos = downPos
                                                var prevMoveMs = downTimeMs
                                                var velX = 0f

                                                var dragDrawingId: String? = null
                                                var dragHandle: HandleKind? = null
                                                var dragOrigDrawing: DrawingDto? = null
                                                var dragStartPt: ChartPt? = null

                                                if (tool == MobileDrawingTool.CURSOR) {
                                                    val hit = hitTestDrawings(
                                                        downPos, drawings, selId, proj,
                                                        handleHitRadiusPx, bodyHitRadiusPx,
                                                    )
                                                    if (hit != null && (hit.handle != null || hit.drawingId == selId)) {
                                                        val target = drawings.firstOrNull { it.id == hit.drawingId && !it.locked }
                                                        if (target != null) {
                                                            dragDrawingId = target.id
                                                            dragHandle = hit.handle
                                                            dragOrigDrawing = target
                                                            dragStartPt = ChartPt(proj.xToTime(downPos.x), proj.yToPrice(downPos.y))
                                                        }
                                                    }
                                                }

                                                val brushPts = mutableListOf<ChartPt>()
                                                val snappedDown = applyMagnetSnap(
                                                    downPos.x, downPos.y, proj, latestMagnet, weakMagnetRadiusPx,
                                                )
                                                if (tool == MobileDrawingTool.BRUSH) {
                                                    brushPts.add(snappedDown)
                                                    draftPreview = DrawingDraftPreview(tool, snappedDown, snappedDown, brushPoints = brushPts.toList())
                                                }

                                                val longPressJob = if (tool == MobileDrawingTool.CURSOR && dragDrawingId == null) {
                                                    scope.launch {
                                                        delay(280L)
                                                        if (!movedBeyondSlop && !hadMultiTouch) {
                                                            isCrosshairScrub = true
                                                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                                            val pCur = latestProjection ?: return@launch
                                                            val idx = pCur.xToIdx(downPos.x).roundToInt().coerceIn(0, max(0, pCur.barCount - 1))
                                                            crosshairIdx = idx
                                                            crosshairPrice = pCur.yToPrice(downPos.y)
                                                        }
                                                    }
                                                } else null

                                                try {
                                                    while (true) {
                                                        val event = awaitPointerEvent()
                                                        val pressed = event.changes.filter { it.pressed }
                                                        if (pressed.isEmpty()) break

                                                        val liveCandles = latestCandles
                                                        val liveN = liveCandles.size
                                                        val livePlotW = latestPlotSize.width.toFloat().coerceAtLeast(1f)
                                                        val livePlotH = latestPlotSize.height.toFloat().coerceAtLeast(1f)
                                                        if (liveN <= 0) break

                                                        if (pressed.size >= 2) {
                                                            longPressJob?.cancel()
                                                            isCrosshairScrub = false
                                                            dragDrawingId = null
                                                            draftPreview = null

                                                            // Keep tracking the exact same 2 pointer IDs (immune to stray palm 3rd touch!)
                                                            val existingA = pinchIdA?.let { id -> pressed.firstOrNull { it.id == id } }
                                                            val existingB = pinchIdB?.let { id -> pressed.firstOrNull { it.id == id } }
                                                            val pairChanged = !inPinchNow || existingA == null || existingB == null

                                                            val pA = if (pairChanged) pressed[0] else existingA!!
                                                            val pB = if (pairChanged) pressed[1] else existingB!!
                                                            val centroid = Offset(
                                                                (pA.position.x + pB.position.x) * 0.5f,
                                                                (pA.position.y + pB.position.y) * 0.5f,
                                                            )
                                                            val rawSpan = hypot(pB.position.x - pA.position.x, pB.position.y - pA.position.y)

                                                            if (pairChanged) {
                                                                if (rawSpan >= 24f) {
                                                                    inPinchNow = true
                                                                    hadMultiTouch = true
                                                                    movedBeyondSlop = true
                                                                    pinchIdA = pA.id
                                                                    pinchIdB = pB.id
                                                                    pinchStartSpan = rawSpan.coerceAtLeast(32f)
                                                                    pinchStartVisStart = viewport.visStart
                                                                    pinchStartVisCount = viewport.visCount
                                                                    pinchFirstBarTime = liveCandles.first().time
                                                                    pinchStartAnchorFracX = (centroid.x / livePlotW).toDouble().coerceIn(0.0, 1.0)
                                                                    pinchStartCentroidY = centroid.y
                                                                    val pb = viewport.resolvePriceBounds(liveCandles)
                                                                    if (pb != null) {
                                                                        pinchStartPMin = pb.first
                                                                        pinchStartPMax = pb.second
                                                                    }
                                                                    crosshairIdx = null
                                                                    crosshairPrice = null
                                                                }
                                                            } else if (rawSpan >= 20f) {
                                                                // Rebase pinchStartVisStart cleanly if older bars prepended mid-pinch!
                                                                val curFirstT = liveCandles.first().time
                                                                if (curFirstT != pinchFirstBarTime && pinchFirstBarTime > 0L) {
                                                                    val shift = liveCandles.indexOfFirst { it.time >= pinchFirstBarTime }.coerceAtLeast(0)
                                                                    pinchStartVisStart += shift.toDouble()
                                                                    pinchFirstBarTime = curFirstT
                                                                }
                                                                val scaleX = (rawSpan / pinchStartSpan).toDouble().coerceIn(0.15, 8.0)
                                                                val curAnchorFracX = (centroid.x / livePlotW).toDouble().coerceIn(-0.5, 1.5)
                                                                viewport.applyPinchTransform(
                                                                    startVisStart = pinchStartVisStart,
                                                                    startVisCount = pinchStartVisCount,
                                                                    startAnchorFracX = pinchStartAnchorFracX,
                                                                    curAnchorFracX = curAnchorFracX,
                                                                    scaleX = scaleX,
                                                                    candleCount = liveN,
                                                                )
                                                                if (!viewport.autoScale && pinchStartPMax > pinchStartPMin) {
                                                                    viewport.applyManualYTransform(
                                                                        startPMin = pinchStartPMin,
                                                                        startPMax = pinchStartPMax,
                                                                        panDeltaYPx = centroid.y - pinchStartCentroidY,
                                                                        plotHeightPx = livePlotH,
                                                                        zoomFactor = 1.0,
                                                                    )
                                                                }
                                                                if (latestShouldBackfill(liveN)) latestBackfill()
                                                            }
                                                            pressed.forEach { if (it.positionChanged()) it.consume() }
                                                            continue
                                                        }

                                                        // Smooth 2->1 finger transition: re-anchor baseline cleanly with ZERO jump!
                                                        if (inPinchNow) {
                                                            inPinchNow = false
                                                            pinchIdA = null
                                                            pinchIdB = null
                                                            val rem = pressed[0].position
                                                            panStartPos = rem
                                                            panStartVisStart = viewport.visStart
                                                            panFirstBarTime = liveCandles.first().time
                                                            panStartBounds = viewport.resolvePriceBounds(liveCandles)
                                                            prevSinglePos = rem
                                                            prevMoveMs = System.currentTimeMillis()
                                                            velX = 0f
                                                            if (pressed[0].positionChanged()) pressed[0].consume()
                                                            continue
                                                        }

                                                        val change = pressed[0]
                                                        val curPos = change.position
                                                        val distFromDown = hypot(curPos.x - downPos.x, curPos.y - downPos.y)
                                                        if (!movedBeyondSlop && distFromDown > touchSlopPx) {
                                                            movedBeyondSlop = true
                                                            longPressJob?.cancel()
                                                            // Anchor pan cleanly from the exact point slop was crossed so there's zero initial jump!
                                                            panStartPos = curPos
                                                            panStartVisStart = viewport.visStart
                                                            panFirstBarTime = liveCandles.first().time
                                                            panStartBounds = viewport.resolvePriceBounds(liveCandles)
                                                            prevSinglePos = curPos
                                                            prevMoveMs = System.currentTimeMillis()
                                                        }

                                                        val curProj = latestProjection

                                                        if (isCrosshairScrub && curProj != null) {
                                                            val idx = curProj.xToIdx(curPos.x).roundToInt().coerceIn(0, max(0, curProj.barCount - 1))
                                                            crosshairIdx = idx
                                                            crosshairPrice = curProj.yToPrice(curPos.y)
                                                            if (change.positionChanged()) change.consume()
                                                            continue
                                                        }

                                                        if (dragDrawingId != null && dragOrigDrawing != null && movedBeyondSlop && curProj != null) {
                                                            val snappedCur = applyMagnetSnap(curPos.x, curPos.y, curProj, latestMagnet, weakMagnetRadiusPx)
                                                            val updated = if (dragHandle != null) {
                                                                updateDrawingHandle(dragOrigDrawing, dragHandle, snappedCur)
                                                            } else {
                                                                val start = dragStartPt ?: snappedCur
                                                                val dt = curProj.xToTime(curPos.x) - start.time
                                                                val dp = curProj.yToPrice(curPos.y) - start.price
                                                                translateDrawing(dragOrigDrawing, dt, dp)
                                                            }
                                                            localDrawings = localDrawings.map { if (it.id == updated.id) updated else it }
                                                            if (change.positionChanged()) change.consume()
                                                            continue
                                                        }

                                                        if (tool != MobileDrawingTool.CURSOR && !hadMultiTouch && movedBeyondSlop && curProj != null) {
                                                            val snappedCur = applyMagnetSnap(curPos.x, curPos.y, curProj, latestMagnet, weakMagnetRadiusPx)
                                                            if (tool == MobileDrawingTool.BRUSH) {
                                                                brushPts.add(snappedCur)
                                                                draftPreview = DrawingDraftPreview(tool, snappedDown, snappedCur, brushPoints = brushPts.toList())
                                                            } else if (tool == MobileDrawingTool.HLINE || tool == MobileDrawingTool.HRAY || tool == MobileDrawingTool.VLINE) {
                                                                draftPreview = DrawingDraftPreview(tool, snappedCur, snappedCur)
                                                            } else {
                                                                val p1 = latestPending1 ?: snappedDown
                                                                val p2 = latestPending2
                                                                if (tool == MobileDrawingTool.CHANNEL && p2 != null) {
                                                                    draftPreview = DrawingDraftPreview(tool, p1, p2, p3 = snappedCur)
                                                                } else {
                                                                    draftPreview = DrawingDraftPreview(tool, p1, snappedCur)
                                                                }
                                                            }
                                                            if (change.positionChanged()) change.consume()
                                                            continue
                                                        }

                                                        if ((tool == MobileDrawingTool.CURSOR || hadMultiTouch) && movedBeyondSlop) {
                                                            // Rebase panStartVisStart cleanly if older bars prepended mid-pan!
                                                            val curFirstT = liveCandles.first().time
                                                            if (curFirstT != panFirstBarTime && panFirstBarTime > 0L) {
                                                                val shift = liveCandles.indexOfFirst { it.time >= panFirstBarTime }.coerceAtLeast(0)
                                                                panStartVisStart += shift.toDouble()
                                                                panFirstBarTime = curFirstT
                                                            }
                                                            val stepDx = curPos.x - prevSinglePos.x
                                                            val nowMs = System.currentTimeMillis()
                                                            val dtSec = ((nowMs - prevMoveMs).coerceAtLeast(1L)) / 1000f
                                                            val instVel = stepDx / dtSec
                                                            velX = velX * 0.6f + instVel * 0.4f
                                                            prevMoveMs = nowMs
                                                            prevSinglePos = curPos

                                                            crosshairIdx = null
                                                            crosshairPrice = null
                                                            viewport.applyPanFromBaseline(
                                                                startVisStart = panStartVisStart,
                                                                totalDeltaXPx = curPos.x - panStartPos.x,
                                                                plotWidthPx = livePlotW,
                                                                candleCount = liveN,
                                                            )
                                                            if (latestShouldBackfill(liveN)) latestBackfill()

                                                            val pb = panStartBounds
                                                            if (!viewport.autoScale && pb != null) {
                                                                viewport.applyManualYTransform(
                                                                    startPMin = pb.first,
                                                                    startPMax = pb.second,
                                                                    panDeltaYPx = curPos.y - panStartPos.y,
                                                                    plotHeightPx = livePlotH,
                                                                    zoomFactor = 1.0,
                                                                )
                                                            }
                                                            if (change.positionChanged()) change.consume()
                                                        }
                                                    }
                                                } finally {
                                                    longPressJob?.cancel()
                                                    gestureActiveRef[0] = false
                                                }

                                                val endProj = latestProjection ?: return@awaitEachGesture

                                                if (dragDrawingId != null && movedBeyondSlop) {
                                                    val finalD = localDrawings.firstOrNull { it.id == dragDrawingId }
                                                    if (finalD != null) {
                                                        pushUndoSnapshot()
                                                        suppressDrawingSyncUntilMs[0] = System.currentTimeMillis() + 6000L
                                                        scope.launch {
                                                            OmaCoreBridge.saveDrawing(context, finalD)
                                                            suppressDrawingSyncUntilMs[0] = System.currentTimeMillis() + 2500L
                                                        }
                                                    }
                                                    return@awaitEachGesture
                                                }

                                                if (tool != MobileDrawingTool.CURSOR && !hadMultiTouch) {
                                                    val draft = draftPreview
                                                    draftPreview = null
                                                    when (tool) {
                                                        MobileDrawingTool.BRUSH -> {
                                                            if (brushPts.size >= 2) {
                                                                val d = createDrawing(tool, marketKey, brushPts.first(), brushPoints = brushPts, stepSec = latestStepSec)
                                                                commitDrawing(d, selectAfter = false)
                                                                activeTool = MobileDrawingTool.CURSOR
                                                            }
                                                        }
                                                        MobileDrawingTool.HLINE, MobileDrawingTool.HRAY, MobileDrawingTool.VLINE -> {
                                                            val pt = draft?.p2 ?: snappedDown
                                                            val d = createDrawing(tool, marketKey, pt, stepSec = latestStepSec)
                                                            commitDrawing(d)
                                                            activeTool = MobileDrawingTool.CURSOR
                                                        }
                                                        MobileDrawingTool.TEXT -> {
                                                            pendingTextPoint = snappedDown
                                                            textNoteInput = ""
                                                        }
                                                        MobileDrawingTool.CHANNEL -> {
                                                            if (latestPending1 == null) {
                                                                if (movedBeyondSlop && draft != null) {
                                                                    pendingAnchor1 = draft.p1
                                                                    pendingAnchor2 = draft.p2
                                                                } else {
                                                                    pendingAnchor1 = snappedDown
                                                                }
                                                            } else if (latestPending2 == null) {
                                                                pendingAnchor2 = snappedDown
                                                            } else {
                                                                val d = createDrawing(tool, marketKey, latestPending1!!, latestPending2!!, snappedDown, stepSec = latestStepSec)
                                                                pendingAnchor1 = null
                                                                pendingAnchor2 = null
                                                                commitDrawing(d)
                                                                activeTool = MobileDrawingTool.CURSOR
                                                            }
                                                        }
                                                        else -> {
                                                            if (movedBeyondSlop && draft != null) {
                                                                val d = createDrawing(tool, marketKey, draft.p1, draft.p2, stepSec = latestStepSec)
                                                                pendingAnchor1 = null
                                                                commitDrawing(d)
                                                                activeTool = MobileDrawingTool.CURSOR
                                                            } else if (latestPending1 == null) {
                                                                pendingAnchor1 = snappedDown
                                                            } else {
                                                                val d = createDrawing(tool, marketKey, latestPending1!!, snappedDown, stepSec = latestStepSec)
                                                                pendingAnchor1 = null
                                                                commitDrawing(d)
                                                                activeTool = MobileDrawingTool.CURSOR
                                                            }
                                                        }
                                                    }
                                                    return@awaitEachGesture
                                                }

                                                if (tool == MobileDrawingTool.CURSOR && movedBeyondSlop && !hadMultiTouch && !isCrosshairScrub) {
                                                    startKineticFling(velX)
                                                    return@awaitEachGesture
                                                }

                                                if (!movedBeyondSlop && !hadMultiTouch && !isCrosshairScrub && tool == MobileDrawingTool.CURSOR) {
                                                    val nowMs = System.currentTimeMillis()
                                                    val isDoubleTap = (nowMs - lastTapMs) < 300L &&
                                                        hypot(downPos.x - lastTapPos.x, downPos.y - lastTapPos.y) < 90f
                                                    lastTapMs = nowMs
                                                    lastTapPos = downPos

                                                    if (isDoubleTap) {
                                                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                                        viewport.fitToLatest(latestCandles.size)
                                                        crosshairIdx = null
                                                        crosshairPrice = null
                                                        selectedDrawingId = null
                                                    } else if (latestCrosshairIdx != null) {
                                                        crosshairIdx = null
                                                        crosshairPrice = null
                                                    } else {
                                                        val hit = hitTestDrawings(
                                                            downPos, drawings, selId, endProj,
                                                            handleHitRadiusPx, bodyHitRadiusPx,
                                                        )
                                                        selectedDrawingId = hit?.drawingId
                                                    }
                                                }
                                            }
                                        },
                                    ) {
                                        if (projection != null) {
                                            drawMainPricePane(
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

                                    // BORDERLESS FLOATING TRADINGVIEW LEGEND (ZERO BOXED PILLS!)
                                    Column(
                                        modifier = Modifier
                                            .align(Alignment.TopStart)
                                            .padding(horizontal = 8.dp, vertical = 6.dp),
                                        verticalArrangement = Arrangement.spacedBy(3.dp),
                                    ) {
                                        val inspected = crosshairIdx?.let { activeCandles.getOrNull(it) } ?: lastBar
                                        if (inspected != null) {
                                            val barUp = inspected.close >= inspected.open
                                            val valCol = if (barUp) palette.up else palette.down
                                            Row(
                                                modifier = Modifier.horizontalScroll(rememberScrollState()),
                                                horizontalArrangement = Arrangement.spacedBy(7.dp),
                                                verticalAlignment = Alignment.CenterVertically,
                                            ) {
                                                if (crosshairIdx != null) {
                                                    Text(
                                                        text = formatBarTimestamp(inspected.time),
                                                        color = palette.text,
                                                        fontFamily = FontFamily.Monospace,
                                                        fontSize = 11.5.sp,
                                                        fontWeight = FontWeight.Medium,
                                                    )
                                                } else if (isWideUnfolded) {
                                                    Text(
                                                        text = "$sym · $timeframe",
                                                        color = palette.text,
                                                        fontSize = 13.sp,
                                                        fontWeight = FontWeight.SemiBold,
                                                    )
                                                }
                                                OhlcItem("O", formatPrice(inspected.open, decimals), palette.textMuted, valCol)
                                                OhlcItem("H", formatPrice(inspected.high, decimals), palette.textMuted, valCol)
                                                OhlcItem("L", formatPrice(inspected.low, decimals), palette.textMuted, valCol)
                                                OhlcItem("C", formatPrice(inspected.close, decimals), palette.textMuted, valCol)
                                            }
                                        }

                                        // Clean inline clickable indicator legend items (no borders!)
                                        Row(
                                            modifier = Modifier.horizontalScroll(rememberScrollState()),
                                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                                            verticalAlignment = Alignment.CenterVertically,
                                        ) {
                                            val visEmas = data.emas.filter { it.visible && it.values.isNotEmpty() }
                                            if (visEmas.isNotEmpty()) {
                                                val idx = crosshairIdx ?: activeCandles.lastIndex
                                                Row(
                                                    modifier = Modifier
                                                        .clickable {
                                                            inspectIndicatorId = "ema"
                                                            showIndicatorsSheet = true
                                                        }
                                                        .padding(vertical = 2.dp),
                                                    horizontalArrangement = Arrangement.spacedBy(7.dp),
                                                    verticalAlignment = Alignment.CenterVertically,
                                                ) {
                                                    visEmas.take(3).forEach { ema ->
                                                        val v = ema.values.getOrNull(idx)
                                                        val c = if (ema.color.equals("#FFFFFF", true)) palette.emaSlow
                                                        else Color(com.omacharts.android.data.parseHexColor(ema.color, 0xFFEF4444))
                                                        Text(
                                                            text = "EMA${ema.period} ${v?.let { formatPrice(it, decimals) } ?: ""}",
                                                            color = c,
                                                            fontFamily = FontFamily.Monospace,
                                                            fontSize = 11.5.sp,
                                                            fontWeight = FontWeight.Medium,
                                                        )
                                                    }
                                                }
                                            }
                                            if (cfg.smas.any { it.visible }) {
                                                LegendTextLink("SMA", Color(0xFFF59E0B)) { inspectIndicatorId = "sma"; showIndicatorsSheet = true }
                                            }
                                            if (cfg.vrvp.enabled) {
                                                val srcTag = if (dynamicVrvp?.usedGlobalVolume == true) "GLB" else "NAT"
                                                LegendTextLink("VRVP ${cfg.vrvp.rowCount} $srcTag", palette.textMuted) {
                                                    inspectIndicatorId = "vrvp"
                                                    showIndicatorsSheet = true
                                                }
                                            }
                                            if (cfg.bollinger.enabled) LegendTextLink("BB ${cfg.bollinger.period}", Color(0xFFA78BFA)) { inspectIndicatorId = "bollinger"; showIndicatorsSheet = true }
                                            if (cfg.vwap.enabled) LegendTextLink("VWAP", Color(0xFFF59E0B)) { inspectIndicatorId = "vwap"; showIndicatorsSheet = true }
                                            if (cfg.supertrend.enabled) LegendTextLink("Supertrend", palette.up) { inspectIndicatorId = "supertrend"; showIndicatorsSheet = true }
                                            if (cfg.ichimoku.enabled) LegendTextLink("Ichimoku", Color(0xFF38BDF8)) { inspectIndicatorId = "ichimoku"; showIndicatorsSheet = true }
                                            if (cfg.psar.enabled) LegendTextLink("SAR", palette.up) { inspectIndicatorId = "psar"; showIndicatorsSheet = true }
                                            if (cfg.keltner.enabled) LegendTextLink("KC", Color(0xFF38BDF8)) { inspectIndicatorId = "keltner"; showIndicatorsSheet = true }
                                            if (loadingHistory) LegendTextLink("Loading history…", palette.accent) {}
                                        }
                                    }

                                    // Floating TradingView Tool Group Flyout beside left rail
                                    val flyGroup = openFlyoutGroup
                                    if (isWideUnfolded && flyGroup != null) {
                                        DrawingToolFlyoutMenu(
                                            group = flyGroup,
                                            activeTool = activeTool,
                                            palette = palette,
                                            onSelect = { chosen ->
                                                activeTool = chosen
                                                openFlyoutGroup = null
                                                pendingAnchor1 = null
                                                pendingAnchor2 = null
                                                draftPreview = null
                                                if (chosen != MobileDrawingTool.CURSOR) {
                                                    selectedDrawingId = null
                                                    crosshairIdx = null
                                                }
                                            },
                                            modifier = Modifier
                                                .align(Alignment.TopStart)
                                                .padding(start = 6.dp, top = 46.dp),
                                        )
                                    }
                                }

                                // ---------- RIGHT PRICE Y-AXIS (UNIFIED SMOOTH DRAG + DOUBLE-TAP AUTO) ----------
                                Box(
                                    modifier = Modifier
                                        .width(Y_AXIS_WIDTH)
                                        .fillMaxHeight()
                                        .clipToBounds()
                                        .background(palette.surface)
                                        .border(0.5.dp, palette.border)
                                        .pointerInput(Unit) {
                                            var lastAxisTapMs = 0L
                                            awaitEachGesture {
                                                val down = awaitFirstDown(requireUnconsumed = false)
                                                gestureActiveRef[0] = true
                                                val startY = down.position.y
                                                val startBounds = viewport.resolvePriceBounds(latestCandles)
                                                var dragged = false
                                                try {
                                                    while (true) {
                                                        val ev = awaitPointerEvent()
                                                        val p = ev.changes.firstOrNull { it.pressed } ?: break
                                                        val dy = p.position.y - startY
                                                        if (!dragged && abs(dy) > 6f) dragged = true
                                                        if (dragged && startBounds != null) {
                                                            viewport.applyYAxisZoomFromBaseline(startBounds.first, startBounds.second, dy)
                                                            if (p.positionChanged()) p.consume()
                                                        }
                                                    }
                                                } finally {
                                                    gestureActiveRef[0] = false
                                                }
                                                if (!dragged) {
                                                    val nowMs = System.currentTimeMillis()
                                                    if (nowMs - lastAxisTapMs < 320L) {
                                                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                                        viewport.autoScale = true
                                                        lastAxisTapMs = 0L
                                                    } else {
                                                        lastAxisTapMs = nowMs
                                                    }
                                                }
                                            }
                                        },
                                ) {
                                    if (projection != null) {
                                        val tickRowH = with(density) { 18.dp.roundToPx() }
                                        val tickHalfH = tickRowH / 2
                                        val pocHalfH = with(density) { 11.dp.roundToPx() }
                                        val crossHalfH = with(density) { 12.dp.roundToPx() }
                                        val avoidMarkPx = with(density) { (if (cfg.showCountdown) 28.dp else 20.dp).toPx() }
                                        val avoidPocPx = with(density) { 20.dp.toPx() }
                                        val avoidCrossPx = with(density) { 21.dp.toPx() }
                                        val yLastCheck = lastBar?.let { projection.priceToY(it.close) }
                                        val yPocRaw = if (cfg.vrvp.enabled && cfg.vrvp.showPoc && dynamicVrvp != null) {
                                            projection.priceToY(dynamicVrvp.pocPrice)
                                        } else null
                                        // Prevent POC red tag from colliding behind the Live Mark Price pill!
                                        val showPocTag = yPocRaw != null &&
                                            (yLastCheck == null || abs(yPocRaw - yLastCheck) >= avoidMarkPx)
                                        val yCrossCheck = crosshairPrice?.let { projection.priceToY(it) }

                                        for (tick in priceTicks) {
                                            val yPx = tick.yPx
                                            val collidesLast = yLastCheck != null && abs(yPx - yLastCheck) < avoidMarkPx
                                            val collidesPoc = showPocTag && yPocRaw != null && abs(yPx - yPocRaw) < avoidPocPx
                                            val collidesCross = yCrossCheck != null && abs(yPx - yCrossCheck) < avoidCrossPx
                                            if (collidesLast || collidesPoc || collidesCross) continue
                                            Box(
                                                modifier = Modifier
                                                    .fillMaxWidth()
                                                    .height(18.dp)
                                                    .offset {
                                                        IntOffset(
                                                            0,
                                                            (yPx.roundToInt() - tickHalfH).coerceIn(1, max(1, plotSize.height - tickRowH - 1)),
                                                        )
                                                    }
                                                    .padding(horizontal = 5.dp),
                                                contentAlignment = Alignment.CenterEnd,
                                            ) {
                                                Text(
                                                    text = formatPrice(tick.price, decimals),
                                                    color = if (tick.isMajor) palette.text.copy(alpha = 0.90f) else palette.textMuted,
                                                    fontFamily = FontFamily.Monospace,
                                                    fontSize = 11.5.sp,
                                                    fontWeight = if (tick.isMajor) FontWeight.SemiBold else FontWeight.Normal,
                                                    textAlign = TextAlign.End,
                                                    maxLines = 1,
                                                    softWrap = false,
                                                )
                                            }
                                        }

                                        if (showPocTag && yPocRaw != null && dynamicVrvp != null) {
                                            val yPoc = yPocRaw.roundToInt()
                                            if (yPoc in pocHalfH..(plotSize.height - pocHalfH)) {
                                                Box(
                                                    modifier = Modifier
                                                        .fillMaxWidth()
                                                        .offset { IntOffset(0, yPoc - pocHalfH) }
                                                        .padding(horizontal = 2.dp)
                                                        .clip(RoundedCornerShape(3.dp))
                                                        .background(Color(0xFF991B1B))
                                                        .padding(horizontal = 4.dp, vertical = 2.dp),
                                                ) {
                                                    Text(
                                                        text = formatPrice(dynamicVrvp.pocPrice, decimals),
                                                        color = Color.White,
                                                        fontFamily = FontFamily.Monospace,
                                                        fontSize = 10.5.sp,
                                                        fontWeight = FontWeight.SemiBold,
                                                        textAlign = TextAlign.End,
                                                        maxLines = 1,
                                                        softWrap = false,
                                                        modifier = Modifier.fillMaxWidth(),
                                                    )
                                                }
                                            }
                                        }

                                        val cp = crosshairPrice
                                        if (cp != null) {
                                            val yCross = projection.priceToY(cp).roundToInt()
                                            Box(
                                                modifier = Modifier
                                                    .fillMaxWidth()
                                                    .offset { IntOffset(0, (yCross - crossHalfH).coerceIn(2, max(2, plotSize.height - crossHalfH * 2 - 2))) }
                                                    .padding(horizontal = 2.dp)
                                                    .clip(RoundedCornerShape(3.dp))
                                                    .background(palette.surfaceAlt)
                                                    .border(0.75.dp, palette.accent, RoundedCornerShape(3.dp))
                                                    .padding(horizontal = 4.dp, vertical = 2.dp),
                                            ) {
                                                Text(
                                                    text = formatPrice(cp, decimals),
                                                    color = palette.text,
                                                    fontFamily = FontFamily.Monospace,
                                                    fontSize = 11.sp,
                                                    fontWeight = FontWeight.SemiBold,
                                                    textAlign = TextAlign.End,
                                                    maxLines = 1,
                                                    softWrap = false,
                                                    modifier = Modifier.fillMaxWidth(),
                                                )
                                            }
                                        }

                                        if (lastBar != null) {
                                            val up = lastBar.close >= lastBar.open
                                            val pillBg = if (up) palette.up else palette.down
                                            val pillH = with(density) { (if (cfg.showCountdown) 34.dp else 21.dp).roundToPx() }
                                            val yLast = projection.priceToY(lastBar.close).roundToInt()
                                            Column(
                                                modifier = Modifier
                                                    .fillMaxWidth()
                                                    .offset {
                                                        IntOffset(0, (yLast - pillH / 2).coerceIn(2, max(2, plotSize.height - pillH - 2)))
                                                    }
                                                    .padding(horizontal = 2.dp)
                                                    .clip(RoundedCornerShape(3.dp))
                                                    .background(pillBg)
                                                    .padding(horizontal = 4.dp, vertical = 2.dp),
                                                horizontalAlignment = Alignment.End,
                                            ) {
                                                Text(
                                                    text = formatPrice(lastBar.close, decimals),
                                                    color = Color.White,
                                                    fontFamily = FontFamily.Monospace,
                                                    fontWeight = FontWeight.Bold,
                                                    fontSize = 11.5.sp,
                                                    lineHeight = 13.5.sp,
                                                    maxLines = 1,
                                                    softWrap = false,
                                                )
                                                if (cfg.showCountdown) {
                                                    Text(
                                                        text = countdownText,
                                                        color = Color.White.copy(alpha = 0.92f),
                                                        fontFamily = FontFamily.Monospace,
                                                        fontWeight = FontWeight.Medium,
                                                        fontSize = 10.5.sp,
                                                        lineHeight = 12.5.sp,
                                                        maxLines = 1,
                                                        softWrap = false,
                                                    )
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // ---------- ALL 8 OSCILLATOR SUB-PANES ----------
                            if (cfg.vmc.enabled) {
                                HorizontalDivider(color = palette.border, thickness = 0.5.dp)
                                OscillatorPaneRow(
                                    title = "VMC Cipher B",
                                    palette = palette,
                                    modifier = Modifier.fillMaxWidth().weight(oscWeight),
                                    axisLabels = listOf("+60", "0", "-60"),
                                    onSettings = { inspectIndicatorId = "vmc"; showIndicatorsSheet = true },
                                    onClose = { updateIndicatorConfig(cfg.copy(vmc = cfg.vmc.copy(enabled = false))) },
                                ) {
                                    Canvas(modifier = Modifier.fillMaxSize()) { drawVmcPane(data, viewport.visStart, viewport.visCount) }
                                }
                            }
                            if (cfg.rsiPane.enabled) {
                                HorizontalDivider(color = palette.border, thickness = 0.5.dp)
                                val lastRsi = data.rsiPane.rsi.lastOrNull()
                                OscillatorPaneRow(
                                    title = "RSI (${cfg.rsiPane.period}) ${lastRsi?.let { "%.1f".format(it) } ?: ""}",
                                    palette = palette,
                                    modifier = Modifier.fillMaxWidth().weight(oscWeight),
                                    axisLabels = listOf("70", "50", "30"),
                                    onSettings = { inspectIndicatorId = "rsi"; showIndicatorsSheet = true },
                                    onClose = { updateIndicatorConfig(cfg.copy(rsiPane = cfg.rsiPane.copy(enabled = false))) },
                                ) {
                                    Canvas(modifier = Modifier.fillMaxSize()) { drawRsiPane(data, viewport.visStart, viewport.visCount, palette) }
                                }
                            }
                            if (cfg.macd.enabled) {
                                HorizontalDivider(color = palette.border, thickness = 0.5.dp)
                                OscillatorPaneRow(
                                    title = "MACD (${cfg.macd.fastLen}, ${cfg.macd.slowLen}, ${cfg.macd.signalLen})",
                                    palette = palette,
                                    modifier = Modifier.fillMaxWidth().weight(oscWeight),
                                    axisLabels = listOf("+", "0", "-"),
                                    onSettings = { inspectIndicatorId = "macd"; showIndicatorsSheet = true },
                                    onClose = { updateIndicatorConfig(cfg.copy(macd = cfg.macd.copy(enabled = false))) },
                                ) {
                                    Canvas(modifier = Modifier.fillMaxSize()) { drawMacdPane(data, viewport.visStart, viewport.visCount, palette) }
                                }
                            }
                            if (cfg.stochRsiPane.enabled) {
                                HorizontalDivider(color = palette.border, thickness = 0.5.dp)
                                OscillatorPaneRow(
                                    title = "StochRSI (${cfg.stochRsiPane.rsiLen}, ${cfg.stochRsiPane.stochLen})",
                                    palette = palette,
                                    modifier = Modifier.fillMaxWidth().weight(oscWeight),
                                    axisLabels = listOf("80", "50", "20"),
                                    onSettings = { inspectIndicatorId = "stochrsi"; showIndicatorsSheet = true },
                                    onClose = { updateIndicatorConfig(cfg.copy(stochRsiPane = cfg.stochRsiPane.copy(enabled = false))) },
                                ) {
                                    Canvas(modifier = Modifier.fillMaxSize()) { drawStochRsiPane(data, viewport.visStart, viewport.visCount, palette) }
                                }
                            }
                            if (cfg.squeeze.enabled) {
                                HorizontalDivider(color = palette.border, thickness = 0.5.dp)
                                OscillatorPaneRow(
                                    title = "Squeeze Momentum",
                                    palette = palette,
                                    modifier = Modifier.fillMaxWidth().weight(oscWeight),
                                    axisLabels = listOf("+", "0", "-"),
                                    onSettings = { inspectIndicatorId = "squeeze"; showIndicatorsSheet = true },
                                    onClose = { updateIndicatorConfig(cfg.copy(squeeze = cfg.squeeze.copy(enabled = false))) },
                                ) {
                                    Canvas(modifier = Modifier.fillMaxSize()) { drawSqueezePane(data, viewport.visStart, viewport.visCount, palette) }
                                }
                            }
                            if (cfg.atr.enabled) {
                                HorizontalDivider(color = palette.border, thickness = 0.5.dp)
                                val lastAtr = data.atr.lastOrNull()
                                OscillatorPaneRow(
                                    title = "ATR (${cfg.atr.period}) ${lastAtr?.let { formatPrice(it, decimals) } ?: ""}",
                                    palette = palette,
                                    modifier = Modifier.fillMaxWidth().weight(oscWeight),
                                    axisLabels = listOf("Hi", "Lo"),
                                    onSettings = { inspectIndicatorId = "atr"; showIndicatorsSheet = true },
                                    onClose = { updateIndicatorConfig(cfg.copy(atr = cfg.atr.copy(enabled = false))) },
                                ) {
                                    Canvas(modifier = Modifier.fillMaxSize()) { drawAtrPane(data, viewport.visStart, viewport.visCount, palette) }
                                }
                            }
                            if (cfg.adx.enabled) {
                                HorizontalDivider(color = palette.border, thickness = 0.5.dp)
                                val lastAdx = data.adx.adx.lastOrNull()
                                OscillatorPaneRow(
                                    title = "ADX (${cfg.adx.period}) ${lastAdx?.let { "%.1f".format(it) } ?: ""}",
                                    palette = palette,
                                    modifier = Modifier.fillMaxWidth().weight(oscWeight),
                                    axisLabels = listOf("60", "25", "0"),
                                    onSettings = { inspectIndicatorId = "adx"; showIndicatorsSheet = true },
                                    onClose = { updateIndicatorConfig(cfg.copy(adx = cfg.adx.copy(enabled = false))) },
                                ) {
                                    Canvas(modifier = Modifier.fillMaxSize()) { drawAdxPane(data, viewport.visStart, viewport.visCount, palette) }
                                }
                            }
                            if (cfg.cvd.enabled) {
                                HorizontalDivider(color = palette.border, thickness = 0.5.dp)
                                OscillatorPaneRow(
                                    title = "CVD",
                                    palette = palette,
                                    modifier = Modifier.fillMaxWidth().weight(oscWeight),
                                    axisLabels = listOf("+", "-"),
                                    onSettings = { inspectIndicatorId = "cvd"; showIndicatorsSheet = true },
                                    onClose = { updateIndicatorConfig(cfg.copy(cvd = cfg.cvd.copy(enabled = false))) },
                                ) {
                                    Canvas(modifier = Modifier.fillMaxSize()) { drawCvdPane(data, viewport.visStart, viewport.visCount, palette) }
                                }
                            }

                            // ---------- BOTTOM TIME X-AXIS + CORNER A/L/FIT ----------
                            HorizontalDivider(color = palette.border, thickness = 0.5.dp)
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(X_AXIS_HEIGHT)
                                    .background(palette.surface),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Box(
                                    modifier = Modifier
                                        .weight(1f)
                                        .fillMaxHeight()
                                        .pointerInput(Unit) {
                                            var lastAxisTapMs = 0L
                                            awaitEachGesture {
                                                val down = awaitFirstDown(requireUnconsumed = false)
                                                flingJob?.cancel()
                                                gestureActiveRef[0] = true
                                                val startX = down.position.x
                                                var startVisStart = viewport.visStart
                                                val startVisCount = viewport.visCount
                                                var axisFirstBarTime = latestCandles.firstOrNull()?.time ?: 0L
                                                var dragged = false
                                                try {
                                                    while (true) {
                                                        val ev = awaitPointerEvent()
                                                        val p = ev.changes.firstOrNull { it.pressed } ?: break
                                                        val dx = p.position.x - startX
                                                        if (!dragged && abs(dx) > 6f) dragged = true
                                                        val liveCandles = latestCandles
                                                        if (dragged && liveCandles.isNotEmpty()) {
                                                            val curFirstT = liveCandles.first().time
                                                            if (curFirstT != axisFirstBarTime && axisFirstBarTime > 0L) {
                                                                val shift = liveCandles.indexOfFirst { it.time >= axisFirstBarTime }.coerceAtLeast(0)
                                                                startVisStart += shift.toDouble()
                                                                axisFirstBarTime = curFirstT
                                                            }
                                                            viewport.applyXAxisScale(startVisStart, startVisCount, dx, liveCandles.size)
                                                            if (latestShouldBackfill(liveCandles.size)) latestBackfill()
                                                            if (p.positionChanged()) p.consume()
                                                        }
                                                    }
                                                } finally {
                                                    gestureActiveRef[0] = false
                                                }
                                                if (!dragged) {
                                                    val nowMs = System.currentTimeMillis()
                                                    if (nowMs - lastAxisTapMs < 320L) {
                                                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                                        viewport.fitToLatest(latestCandles.size)
                                                        lastAxisTapMs = 0L
                                                    } else {
                                                        lastAxisTapMs = nowMs
                                                    }
                                                }
                                            }
                                        },
                                ) {
                                    if (projection != null) {
                                        val lblW = with(density) { 62.dp.roundToPx() }
                                        val halfLblW = lblW / 2
                                        for (tick in timeTicks) {
                                            Box(
                                                modifier = Modifier
                                                    .width(62.dp)
                                                    .fillMaxHeight()
                                                    .offset {
                                                        IntOffset(
                                                            (tick.xPx.roundToInt() - halfLblW).coerceIn(2, max(2, plotSize.width - lblW - 2)),
                                                            0,
                                                        )
                                                    },
                                                contentAlignment = Alignment.Center,
                                            ) {
                                                Text(
                                                    text = tick.label,
                                                    color = if (tick.isMajor) palette.text.copy(alpha = 0.90f) else palette.textMuted,
                                                    fontFamily = FontFamily.Monospace,
                                                    fontSize = 11.5.sp,
                                                    fontWeight = if (tick.isMajor) FontWeight.SemiBold else FontWeight.Normal,
                                                    textAlign = TextAlign.Center,
                                                    maxLines = 1,
                                                    softWrap = false,
                                                )
                                            }
                                        }
                                        val cIdx = crosshairIdx
                                        if (cIdx != null && cIdx in activeCandles.indices) {
                                            val cx = projection.idxToX(cIdx.toDouble()).roundToInt()
                                            val badgeW = with(density) { 108.dp.roundToPx() }
                                            Box(
                                                modifier = Modifier
                                                    .align(Alignment.CenterStart)
                                                    .offset { IntOffset((cx - badgeW / 2).coerceIn(2, max(2, plotSize.width - badgeW - 2)), 0) }
                                                    .clip(RoundedCornerShape(4.dp))
                                                    .background(palette.accent)
                                                    .padding(horizontal = 6.dp, vertical = 3.dp),
                                            ) {
                                                Text(
                                                    text = formatBarTimestamp(activeCandles[cIdx].time),
                                                    color = if (palette.isLight) Color.White else palette.bg,
                                                    fontFamily = FontFamily.Monospace,
                                                    fontWeight = FontWeight.SemiBold,
                                                    fontSize = 11.sp,
                                                    maxLines = 1,
                                                )
                                            }
                                        }
                                    }
                                }

                                Row(
                                    modifier = Modifier
                                        .width(Y_AXIS_WIDTH)
                                        .fillMaxHeight()
                                        .border(0.5.dp, palette.border)
                                        .padding(horizontal = 3.dp),
                                    horizontalArrangement = Arrangement.SpaceEvenly,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    AxisCornerButton("A", viewport.autoScale, palette) { viewport.autoScale = !viewport.autoScale }
                                    AxisCornerButton("L", viewport.logScale, palette) { viewport.logScale = !viewport.logScale }
                                    AxisCornerButton("Fit", false, palette) { viewport.fitToLatest(activeCandles.size) }
                                }
                            }
                        }
                    }
                }
                }

                // Popover (Color Wheel / Width / Style) floats cleanly above the bottom edit dock
                if (selectedDrawing != null && openEditPopover != EditBarPopover.NONE) {
                    DrawingEditPopoverOverlay(
                        drawing = selectedDrawing,
                        openPopover = openEditPopover,
                        palette = palette,
                        onColorChangeLive = { hex ->
                            commitDrawing(
                                drawing = selectedDrawing.copy(color = hex),
                                selectAfter = true,
                                recordUndo = false,
                                debounceMs = 150L,
                            )
                        },
                        onUpdate = { updated ->
                            commitDrawing(updated, selectAfter = true, recordUndo = true, debounceMs = 0L)
                        },
                        onDismissPopover = {
                            localDrawings.firstOrNull { it.id == selectedDrawing.id }?.let { latest ->
                                commitDrawing(latest, selectAfter = true, recordUndo = false, debounceMs = 0L)
                            }
                            openEditPopover = EditBarPopover.NONE
                        },
                    )
                }
            }

            // Dedicated NON-OVERLAPPING bottom Drawing Edit Dock (completely outside Canvas!)
            if (selectedDrawing != null) {
                val drwAlarmCount = data?.alerts.orEmpty().count {
                    it.isArmed() && it.targetDrawingId() == selectedDrawing.id
                }
                DrawingEditDockBar(
                    drawing = selectedDrawing,
                    openPopover = openEditPopover,
                    armedAlertCount = drwAlarmCount,
                    palette = palette,
                    onTogglePopover = { target ->
                        if (openEditPopover == EditBarPopover.COLOR_WHEEL && target != EditBarPopover.COLOR_WHEEL) {
                            localDrawings.firstOrNull { it.id == selectedDrawing.id }?.let { latest ->
                                commitDrawing(latest, selectAfter = true, recordUndo = false, debounceMs = 0L)
                            }
                        }
                        if (target == EditBarPopover.COLOR_WHEEL && openEditPopover != EditBarPopover.COLOR_WHEEL) {
                            pushUndoSnapshot()
                        }
                        openEditPopover = if (openEditPopover == target) EditBarPopover.NONE else target
                    },
                    onToggleLock = {
                        commitDrawing(
                            drawing = selectedDrawing.copy(locked = !selectedDrawing.locked),
                            selectAfter = true,
                            recordUndo = true,
                            debounceMs = 0L,
                        )
                    },
                    onSetAlarm = {
                        openEditPopover = EditBarPopover.NONE
                        alarmSeed = AlarmSheetSeed(
                            targetTab = MobileAlarmTargetTab.DRAWING,
                            drawingId = selectedDrawing.id,
                            openTab = 0,
                        )
                        showAlertsSheet = true
                    },
                    onDelete = {
                        openEditPopover = EditBarPopover.NONE
                        deleteSelectedDrawing(selectedDrawing.id)
                    },
                    onClose = {
                        if (openEditPopover == EditBarPopover.COLOR_WHEEL) {
                            localDrawings.firstOrNull { it.id == selectedDrawing.id }?.let { latest ->
                                commitDrawing(latest, selectAfter = false, recordUndo = false, debounceMs = 0L)
                            }
                        }
                        openEditPopover = EditBarPopover.NONE
                        selectedDrawingId = null
                    },
                )
            }
        }

        if (showIndicatorsSheet) {
            FullIndicatorsSheet(
                config = cfg,
                initialInspectId = inspectIndicatorId,
                palette = palette,
                onChangeConfig = { next -> updateIndicatorConfig(next) },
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
                        reloadNow(resetViewport = false)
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
                        reloadNow(resetViewport = false)
                    }
                },
                onDeleteAlert = { alert ->
                    scope.launch {
                        OmaCoreBridge.removeAlert(context, alert.id)
                        reloadNow(resetViewport = false)
                    }
                },
                onClearLogs = {
                    scope.launch {
                        OmaCoreBridge.clearAllAlertLogs(context)
                        reloadNow(resetViewport = false)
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
                onSelectTimeframe = { tf -> onTimeframeChange(tf) },
                onTogglePin = { tf -> togglePinTimeframe(tf) },
                onAddCustom = { tf -> addCustomTimeframe(tf) },
                onDeleteCustom = { tf -> deleteCustomTimeframe(tf) },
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

@Composable
private fun ToolbarHairline(palette: OmaPalette) {
    Box(
        modifier = Modifier
            .padding(horizontal = 5.dp)
            .width(1.dp)
            .height(22.dp)
            .background(palette.border),
    )
}

@Composable
private fun ToolbarIconButton(
    active: Boolean,
    palette: OmaPalette,
    sizeDp: Dp = 42.dp,
    onClick: () -> Unit,
    content: @Composable () -> Unit,
) {
    Box(
        modifier = Modifier
            .size(sizeDp)
            .clip(RoundedCornerShape(7.dp))
            .background(if (active) palette.accentSoft else Color.Transparent)
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        content()
    }
}

@Composable
private fun FlatTimeframeTab(
    tf: String,
    active: Boolean,
    palette: OmaPalette,
    onClick: () -> Unit,
) {
    Column(
        modifier = Modifier
            .clip(RoundedCornerShape(5.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 9.dp, vertical = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = tf,
            color = if (active) palette.accent else palette.textMuted,
            fontSize = 14.sp,
            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
            maxLines = 1,
        )
        if (active) {
            Spacer(Modifier.height(2.dp))
            Box(
                modifier = Modifier
                    .width(18.dp)
                    .height(2.5.dp)
                    .clip(RoundedCornerShape(1.5.dp))
                    .background(palette.accent),
            )
        }
    }
}

@Composable
private fun TimeframeMenuTrigger(
    activeTimeframe: String,
    activeIsPinned: Boolean,
    open: Boolean,
    palette: OmaPalette,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(5.dp))
            .background(if (open || !activeIsPinned) palette.accentSoft else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = if (activeIsPinned) 6.dp else 9.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        if (!activeIsPinned) {
            Text(
                text = activeTimeframe,
                color = palette.accent,
                fontSize = 14.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
            )
        }
        Icon(
            imageVector = Icons.Outlined.KeyboardArrowDown,
            contentDescription = "Select timeframe",
            tint = if (open || !activeIsPinned) palette.accent else palette.textMuted,
            modifier = Modifier.size(20.dp),
        )
    }
}

@Composable
private fun FlatTextAction(
    label: String,
    active: Boolean,
    palette: OmaPalette,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(5.dp))
            .background(if (active) palette.accentSoft else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 9.dp, vertical = 6.dp),
    ) {
        Text(
            text = label,
            color = if (active) palette.accent else palette.textMuted,
            fontSize = 13.5.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
        )
    }
}

@Composable
private fun OhlcItem(label: String, value: String, labelCol: Color, valCol: Color) {
    Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(label, color = labelCol, fontFamily = FontFamily.Monospace, fontSize = 11.5.sp)
        Text(value, color = valCol, fontFamily = FontFamily.Monospace, fontSize = 11.5.sp, fontWeight = FontWeight.Medium)
    }
}

@Composable
private fun LegendTextLink(text: String, color: Color, onClick: () -> Unit) {
    Text(
        text = text,
        color = color,
        fontFamily = FontFamily.Monospace,
        fontSize = 11.5.sp,
        fontWeight = FontWeight.Medium,
        modifier = Modifier
            .clickable(onClick = onClick)
            .padding(vertical = 2.dp),
    )
}

@Composable
private fun AxisCornerButton(label: String, active: Boolean, palette: OmaPalette, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(4.dp))
            .background(if (active) palette.accentSoft else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 5.dp, vertical = 5.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = if (active) palette.accent else palette.textMuted,
            fontFamily = FontFamily.Monospace,
            fontWeight = FontWeight.SemiBold,
            fontSize = 10.5.sp,
            maxLines = 1,
        )
    }
}

@Composable
private fun OscillatorPaneRow(
    title: String,
    palette: OmaPalette,
    modifier: Modifier,
    axisLabels: List<String>,
    onSettings: () -> Unit,
    onClose: () -> Unit,
    content: @Composable () -> Unit,
) {
    Row(modifier = modifier) {
        Box(modifier = Modifier.weight(1f).fillMaxHeight().clipToBounds()) {
            content()
            Row(
                modifier = Modifier
                    .align(Alignment.TopStart)
                    .padding(horizontal = 8.dp, vertical = 3.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = title,
                    color = palette.textMuted,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Medium,
                )
                Box(
                    modifier = Modifier
                        .size(36.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .clickable(onClick = onSettings),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Outlined.Settings,
                        contentDescription = "Settings",
                        tint = palette.textMuted.copy(alpha = 0.85f),
                        modifier = Modifier.size(20.dp),
                    )
                }
                Box(
                    modifier = Modifier
                        .size(36.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .clickable(onClick = onClose),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Outlined.Close,
                        contentDescription = "Remove",
                        tint = palette.textMuted.copy(alpha = 0.85f),
                        modifier = Modifier.size(20.dp),
                    )
                }
            }
        }
        Column(
            modifier = Modifier
                .width(Y_AXIS_WIDTH)
                .fillMaxHeight()
                .background(palette.surface)
                .border(0.5.dp, palette.border)
                .padding(horizontal = 5.dp, vertical = 5.dp),
            verticalArrangement = Arrangement.SpaceBetween,
            horizontalAlignment = Alignment.End,
        ) {
            axisLabels.forEach { lbl ->
                Text(lbl, color = palette.textMuted, fontFamily = FontFamily.Monospace, fontSize = 11.sp)
            }
        }
    }
}
