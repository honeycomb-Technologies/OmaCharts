package com.omacharts.android.ui

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerId
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.unit.IntSize
import com.omacharts.android.data.CandleDto
import com.omacharts.android.data.ChartPt
import com.omacharts.android.data.DrawingDto
import com.omacharts.android.data.HandleKind
import com.omacharts.android.data.MagnetMode
import com.omacharts.android.data.MobileDrawingTool
import com.omacharts.android.data.applyMagnetSnap
import com.omacharts.android.data.createDrawing
import com.omacharts.android.data.hitTestDrawings
import com.omacharts.android.data.translateDrawing
import com.omacharts.android.data.updateDrawingHandle
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.roundToInt

/**
 * Callbacks and live state accessors bridging the main price Canvas pointer handler with
 * [ChartScreen] state without causing pointer-input restarts on recomposition.
 */
internal class ChartGestureBridge(
    val scope: CoroutineScope,
    val haptic: HapticFeedback,
    val viewport: ChartViewportState,
    val gestureActiveRef: BooleanArray,
    val handleHitRadiusPx: Float,
    val bodyHitRadiusPx: Float,
    val weakMagnetRadiusPx: Float,
    val touchSlopPx: Float,
    val getMarketKey: () -> String,
    val getCandles: () -> List<CandleDto>,
    val getPlotSize: () -> IntSize,
    val getProjection: () -> ChartProjection?,
    val getDrawings: () -> List<DrawingDto>,
    val getTool: () -> MobileDrawingTool,
    val getSelectedId: () -> String?,
    val getMagnet: () -> MagnetMode,
    val getPending1: () -> ChartPt?,
    val getPending2: () -> ChartPt?,
    val getCrosshairIdx: () -> Int?,
    val getStepSec: () -> Long,
    val getDraftPreview: () -> DrawingDraftPreview?,
    val onCancelFling: () -> Unit,
    val onDismissFlyout: () -> Unit,
    val onCheckBackfill: (Int) -> Unit,
    val onSetCrosshair: (Int?, Double?) -> Unit,
    val onSetSelectedId: (String?) -> Unit,
    val onSetTool: (MobileDrawingTool) -> Unit,
    val onSetDraftPreview: (DrawingDraftPreview?) -> Unit,
    val onSetPending1: (ChartPt?) -> Unit,
    val onSetPending2: (ChartPt?) -> Unit,
    val onRequestTextNote: (ChartPt) -> Unit,
    val onUpdateLocalDrawingLive: (DrawingDto) -> Unit,
    val onPersistDraggedDrawing: (DrawingDto) -> Unit,
    val onCommitNewDrawing: (DrawingDto, Boolean) -> Unit,
    val onStartKineticFling: (Float) -> Unit,
) {
    /** Projects this bridge down to pure viewport-navigation callbacks for oscillator sub-panes. */
    fun asOscillatorBridge(): OscillatorGestureBridge = OscillatorGestureBridge(
        scope = scope,
        haptic = haptic,
        viewport = viewport,
        gestureActiveRef = gestureActiveRef,
        touchSlopPx = touchSlopPx,
        getCandles = getCandles,
        getCrosshairIdx = getCrosshairIdx,
        onCancelFling = onCancelFling,
        onDismissFlyout = onDismissFlyout,
        onCheckBackfill = onCheckBackfill,
        onSetCrosshair = onSetCrosshair,
        onClearSelection = { onSetSelectedId(null) },
        onStartKineticFling = onStartKineticFling,
    )
}

/**
 * Navigation-only gesture bridge for oscillator sub-panes (VMC Cipher B, RSI, MACD, StochRSI,
 * Squeeze, ATR, ADX, CVD). Shares the exact same [ChartViewportState] and kinetic physics as the
 * main chart while never creating or mutating main-chart drawings or manual price bounds.
 */
internal class OscillatorGestureBridge(
    val scope: CoroutineScope,
    val haptic: HapticFeedback,
    val viewport: ChartViewportState,
    val gestureActiveRef: BooleanArray,
    val touchSlopPx: Float,
    val getCandles: () -> List<CandleDto>,
    val getCrosshairIdx: () -> Int?,
    val onCancelFling: () -> Unit,
    val onDismissFlyout: () -> Unit,
    val onCheckBackfill: (Int) -> Unit,
    val onSetCrosshair: (Int?, Double?) -> Unit,
    val onClearSelection: () -> Unit,
    val onStartKineticFling: (Float) -> Unit,
)

/** Computes the bar-index shift when historical backfill prepends older candles mid-gesture. */
private fun resolvePrependShift(candles: List<CandleDto>, trackedFirstBarTime: Long): Pair<Double, Long> {
    if (candles.isEmpty()) return 0.0 to trackedFirstBarTime
    val curFirstT = candles.first().time
    if (curFirstT == trackedFirstBarTime || trackedFirstBarTime <= 0L) {
        return 0.0 to curFirstT
    }
    val shift = candles.indexOfFirst { it.time >= trackedFirstBarTime }.coerceAtLeast(0)
    return shift.toDouble() to curFirstT
}

internal fun Modifier.chartCanvasGestures(bridge: ChartGestureBridge): Modifier = pointerInput(Unit) {
    var lastTapMs = 0L
    var lastTapPos = Offset.Zero

    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false)
        bridge.onCancelFling()
        bridge.onDismissFlyout()
        bridge.gestureActiveRef[0] = true

        val downPos = down.position
        val downTimeMs = System.currentTimeMillis()
        val proj = bridge.getProjection() ?: run {
            bridge.gestureActiveRef[0] = false
            return@awaitEachGesture
        }
        val candlesAtDown = bridge.getCandles()
        val tool = bridge.getTool()
        val drawings = bridge.getDrawings()
        val selId = bridge.getSelectedId()

        var movedBeyondSlop = false
        var hadMultiTouch = false
        var inPinchNow = false
        var isCrosshairScrub = false

        var pinchIdA: PointerId? = null
        var pinchIdB: PointerId? = null
        var pinchStartSpan = 1f
        var pinchStartVisStart = bridge.viewport.visStart
        var pinchStartVisCount = bridge.viewport.visCount
        var pinchFirstBarTime = candlesAtDown.firstOrNull()?.time ?: 0L
        var pinchStartAnchorFracX = 0.5
        var pinchStartCentroidY = downPos.y
        var pinchStartPMin = 0.0
        var pinchStartPMax = 1.0

        var panStartPos = downPos
        var panStartVisStart = bridge.viewport.visStart
        var panFirstBarTime = candlesAtDown.firstOrNull()?.time ?: 0L
        var panStartBounds = bridge.viewport.resolvePriceBounds(candlesAtDown)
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
                bridge.handleHitRadiusPx, bridge.bodyHitRadiusPx,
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
            downPos.x, downPos.y, proj, bridge.getMagnet(), bridge.weakMagnetRadiusPx,
        )
        if (tool == MobileDrawingTool.BRUSH) {
            brushPts.add(snappedDown)
            bridge.onSetDraftPreview(DrawingDraftPreview(tool, snappedDown, snappedDown, brushPoints = brushPts.toList()))
        }

        val longPressJob = if (tool == MobileDrawingTool.CURSOR && dragDrawingId == null) {
            bridge.scope.launch {
                delay(280L)
                if (!movedBeyondSlop && !hadMultiTouch) {
                    isCrosshairScrub = true
                    bridge.haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                    val pCur = bridge.getProjection() ?: return@launch
                    val idx = pCur.xToIdx(downPos.x).roundToInt().coerceIn(0, max(0, pCur.barCount - 1))
                    bridge.onSetCrosshair(idx, pCur.yToPrice(downPos.y))
                }
            }
        } else null

        try {
            while (true) {
                val event = awaitPointerEvent()
                val pressed = event.changes.filter { it.pressed }
                if (pressed.isEmpty()) break

                val liveCandles = bridge.getCandles()
                val liveN = liveCandles.size
                val livePlotSize = bridge.getPlotSize()
                val livePlotW = livePlotSize.width.toFloat().coerceAtLeast(1f)
                val livePlotH = livePlotSize.height.toFloat().coerceAtLeast(1f)
                if (liveN <= 0) break

                if (pressed.size >= 2) {
                    longPressJob?.cancel()
                    isCrosshairScrub = false
                    dragDrawingId = null
                    bridge.onSetDraftPreview(null)

                    val existingA = pinchIdA?.let { id -> pressed.firstOrNull { it.id == id } }
                    val existingB = pinchIdB?.let { id -> pressed.firstOrNull { it.id == id } }
                    val pairChanged = !inPinchNow || existingA == null || existingB == null

                    val pA = if (pairChanged) pressed[0] else existingA
                    val pB = if (pairChanged) pressed[1] else existingB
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
                            pinchStartVisStart = bridge.viewport.visStart
                            pinchStartVisCount = bridge.viewport.visCount
                            pinchFirstBarTime = liveCandles.first().time
                            pinchStartAnchorFracX = (centroid.x / livePlotW).toDouble().coerceIn(0.0, 1.0)
                            pinchStartCentroidY = centroid.y
                            val pb = bridge.viewport.resolvePriceBounds(liveCandles)
                            if (pb != null) {
                                pinchStartPMin = pb.first
                                pinchStartPMax = pb.second
                            }
                            bridge.onSetCrosshair(null, null)
                        }
                    } else if (rawSpan >= 20f) {
                        val (shift, nextFirstT) = resolvePrependShift(liveCandles, pinchFirstBarTime)
                        pinchStartVisStart += shift
                        pinchFirstBarTime = nextFirstT
                        val scaleX = (rawSpan / pinchStartSpan).toDouble().coerceIn(0.15, 8.0)
                        val curAnchorFracX = (centroid.x / livePlotW).toDouble().coerceIn(-0.5, 1.5)
                        bridge.viewport.applyPinchTransform(
                            startVisStart = pinchStartVisStart,
                            startVisCount = pinchStartVisCount,
                            startAnchorFracX = pinchStartAnchorFracX,
                            curAnchorFracX = curAnchorFracX,
                            scaleX = scaleX,
                            candleCount = liveN,
                        )
                        if (!bridge.viewport.autoScale && pinchStartPMax > pinchStartPMin) {
                            bridge.viewport.applyManualYTransform(
                                startPMin = pinchStartPMin,
                                startPMax = pinchStartPMax,
                                panDeltaYPx = centroid.y - pinchStartCentroidY,
                                plotHeightPx = livePlotH,
                                zoomFactor = 1.0,
                            )
                        }
                        bridge.onCheckBackfill(liveN)
                    }
                    pressed.forEach { if (it.positionChanged()) it.consume() }
                    continue
                }

                if (inPinchNow) {
                    inPinchNow = false
                    pinchIdA = null
                    pinchIdB = null
                    val rem = pressed[0].position
                    panStartPos = rem
                    panStartVisStart = bridge.viewport.visStart
                    panFirstBarTime = liveCandles.first().time
                    panStartBounds = bridge.viewport.resolvePriceBounds(liveCandles)
                    prevSinglePos = rem
                    prevMoveMs = System.currentTimeMillis()
                    velX = 0f
                    if (pressed[0].positionChanged()) pressed[0].consume()
                    continue
                }

                val change = pressed[0]
                val curPos = change.position
                val distFromDown = hypot(curPos.x - downPos.x, curPos.y - downPos.y)
                if (!movedBeyondSlop && distFromDown > bridge.touchSlopPx) {
                    movedBeyondSlop = true
                    longPressJob?.cancel()
                    panStartPos = curPos
                    panStartVisStart = bridge.viewport.visStart
                    panFirstBarTime = liveCandles.first().time
                    panStartBounds = bridge.viewport.resolvePriceBounds(liveCandles)
                    prevSinglePos = curPos
                    prevMoveMs = System.currentTimeMillis()
                }

                val curProj = bridge.getProjection()

                if (isCrosshairScrub && curProj != null) {
                    val idx = curProj.xToIdx(curPos.x).roundToInt().coerceIn(0, max(0, curProj.barCount - 1))
                    bridge.onSetCrosshair(idx, curProj.yToPrice(curPos.y))
                    if (change.positionChanged()) change.consume()
                    continue
                }

                if (dragDrawingId != null && dragOrigDrawing != null && movedBeyondSlop && curProj != null) {
                    val snappedCur = applyMagnetSnap(curPos.x, curPos.y, curProj, bridge.getMagnet(), bridge.weakMagnetRadiusPx)
                    val updated = if (dragHandle != null) {
                        updateDrawingHandle(dragOrigDrawing, dragHandle, snappedCur)
                    } else {
                        val start = dragStartPt ?: snappedCur
                        val dt = curProj.xToTime(curPos.x) - start.time
                        val dp = curProj.yToPrice(curPos.y) - start.price
                        translateDrawing(dragOrigDrawing, dt, dp)
                    }
                    bridge.onUpdateLocalDrawingLive(updated)
                    if (change.positionChanged()) change.consume()
                    continue
                }

                if (tool != MobileDrawingTool.CURSOR && !hadMultiTouch && movedBeyondSlop && curProj != null) {
                    val snappedCur = applyMagnetSnap(curPos.x, curPos.y, curProj, bridge.getMagnet(), bridge.weakMagnetRadiusPx)
                    val nextDraft = when (tool) {
                        MobileDrawingTool.BRUSH -> {
                            brushPts.add(snappedCur)
                            DrawingDraftPreview(tool, snappedDown, snappedCur, brushPoints = brushPts.toList())
                        }
                        MobileDrawingTool.HLINE, MobileDrawingTool.HRAY, MobileDrawingTool.VLINE -> {
                            DrawingDraftPreview(tool, snappedCur, snappedCur)
                        }
                        else -> {
                            val p1 = bridge.getPending1() ?: snappedDown
                            val p2 = bridge.getPending2()
                            if (tool == MobileDrawingTool.CHANNEL && p2 != null) {
                                DrawingDraftPreview(tool, p1, p2, p3 = snappedCur)
                            } else {
                                DrawingDraftPreview(tool, p1, snappedCur)
                            }
                        }
                    }
                    bridge.onSetDraftPreview(nextDraft)
                    if (change.positionChanged()) change.consume()
                    continue
                }

                if ((tool == MobileDrawingTool.CURSOR || hadMultiTouch) && movedBeyondSlop) {
                    val (shift, nextFirstT) = resolvePrependShift(liveCandles, panFirstBarTime)
                    panStartVisStart += shift
                    panFirstBarTime = nextFirstT
                    val stepDx = curPos.x - prevSinglePos.x
                    val nowMs = System.currentTimeMillis()
                    val dtSec = ((nowMs - prevMoveMs).coerceAtLeast(1L)) / 1000f
                    val instVel = stepDx / dtSec
                    velX = velX * 0.6f + instVel * 0.4f
                    prevMoveMs = nowMs
                    prevSinglePos = curPos

                    bridge.onSetCrosshair(null, null)
                    bridge.viewport.applyPanFromBaseline(
                        startVisStart = panStartVisStart,
                        totalDeltaXPx = curPos.x - panStartPos.x,
                        plotWidthPx = livePlotW,
                        candleCount = liveN,
                    )
                    bridge.onCheckBackfill(liveN)

                    val pb = panStartBounds
                    if (!bridge.viewport.autoScale && pb != null) {
                        bridge.viewport.applyManualYTransform(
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
            bridge.gestureActiveRef[0] = false
        }

        val endProj = bridge.getProjection() ?: return@awaitEachGesture

        if (dragDrawingId != null && movedBeyondSlop) {
            bridge.getDrawings().firstOrNull { it.id == dragDrawingId }?.let { finalD ->
                bridge.onPersistDraggedDrawing(finalD)
            }
            return@awaitEachGesture
        }

        if (tool != MobileDrawingTool.CURSOR && !hadMultiTouch) {
            val draft = bridge.getDraftPreview()
            bridge.onSetDraftPreview(null)
            val mKey = bridge.getMarketKey()
            val stepSec = bridge.getStepSec()
            val p1 = bridge.getPending1()
            val p2 = bridge.getPending2()
            when (tool) {
                MobileDrawingTool.BRUSH -> {
                    if (brushPts.size >= 2) {
                        val d = createDrawing(tool, mKey, brushPts.first(), brushPoints = brushPts, stepSec = stepSec)
                        bridge.onCommitNewDrawing(d, false)
                        bridge.onSetTool(MobileDrawingTool.CURSOR)
                    }
                }
                MobileDrawingTool.HLINE, MobileDrawingTool.HRAY, MobileDrawingTool.VLINE -> {
                    val pt = draft?.p2 ?: snappedDown
                    val d = createDrawing(tool, mKey, pt, stepSec = stepSec)
                    bridge.onCommitNewDrawing(d, true)
                    bridge.onSetTool(MobileDrawingTool.CURSOR)
                }
                MobileDrawingTool.TEXT -> bridge.onRequestTextNote(snappedDown)
                MobileDrawingTool.CHANNEL -> {
                    if (p1 == null) {
                        if (movedBeyondSlop && draft != null) {
                            bridge.onSetPending1(draft.p1)
                            bridge.onSetPending2(draft.p2)
                        } else {
                            bridge.onSetPending1(snappedDown)
                        }
                    } else if (p2 == null) {
                        bridge.onSetPending2(snappedDown)
                    } else {
                        val d = createDrawing(tool, mKey, p1, p2, snappedDown, stepSec = stepSec)
                        bridge.onSetPending1(null)
                        bridge.onSetPending2(null)
                        bridge.onCommitNewDrawing(d, true)
                        bridge.onSetTool(MobileDrawingTool.CURSOR)
                    }
                }
                else -> {
                    if (movedBeyondSlop && draft != null) {
                        val d = createDrawing(tool, mKey, draft.p1, draft.p2, stepSec = stepSec)
                        bridge.onSetPending1(null)
                        bridge.onCommitNewDrawing(d, true)
                        bridge.onSetTool(MobileDrawingTool.CURSOR)
                    } else if (p1 == null) {
                        bridge.onSetPending1(snappedDown)
                    } else {
                        val d = createDrawing(tool, mKey, p1, snappedDown, stepSec = stepSec)
                        bridge.onSetPending1(null)
                        bridge.onCommitNewDrawing(d, true)
                        bridge.onSetTool(MobileDrawingTool.CURSOR)
                    }
                }
            }
            return@awaitEachGesture
        }

        if (tool == MobileDrawingTool.CURSOR && movedBeyondSlop && !hadMultiTouch && !isCrosshairScrub) {
            bridge.onStartKineticFling(velX)
            return@awaitEachGesture
        }

        if (!movedBeyondSlop && !hadMultiTouch && !isCrosshairScrub && tool == MobileDrawingTool.CURSOR) {
            val nowMs = System.currentTimeMillis()
            val isDoubleTap = (nowMs - lastTapMs) < 300L &&
                hypot(downPos.x - lastTapPos.x, downPos.y - lastTapPos.y) < 90f
            lastTapMs = nowMs
            lastTapPos = downPos

            if (isDoubleTap) {
                bridge.haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                bridge.viewport.fitToLatest(bridge.getCandles().size)
                bridge.onSetCrosshair(null, null)
                bridge.onSetSelectedId(null)
            } else if (bridge.getCrosshairIdx() != null) {
                bridge.onSetCrosshair(null, null)
            } else {
                val hit = hitTestDrawings(
                    downPos, drawings, selId, endProj,
                    bridge.handleHitRadiusPx, bridge.bodyHitRadiusPx,
                )
                bridge.onSetSelectedId(hit?.drawingId)
            }
        }
    }
}

/**
 * Full TradingView-grade touch controls for oscillator sub-panes (VMC Cipher B, RSI, MACD,
 * StochRSI, Squeeze, ATR, ADX, CVD), synchronized 1:1 with the main price chart's viewport:
 * - 1-finger horizontal drag + kinetic inertia fling + left-edge history backfill
 * - 2-finger pinch-zoom (spread/compress) + simultaneous centroid panning with zero drift
 * - Long-press crosshair scrub synchronized vertically across main chart, oscillators & time axis
 * - Double-tap to fit/reset viewport; single tap dismisses active crosshair or drawing selection
 */
internal fun Modifier.oscillatorCanvasGestures(bridge: OscillatorGestureBridge): Modifier = pointerInput(bridge) {
    var lastTapMs = -10_000L
    var lastTapPos = Offset.Zero

    fun xToBarIdx(x: Float, plotW: Float, candleCount: Int): Int {
        val idxF = bridge.viewport.visStart + (x.toDouble() / plotW.toDouble()) * bridge.viewport.visCount
        return idxF.roundToInt().coerceIn(0, max(0, candleCount - 1))
    }

    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false)
        bridge.onCancelFling()
        bridge.onDismissFlyout()
        bridge.gestureActiveRef[0] = true

        val downPos = down.position
        val candlesAtDown = bridge.getCandles()
        if (candlesAtDown.isEmpty()) {
            bridge.gestureActiveRef[0] = false
            return@awaitEachGesture
        }

        var movedBeyondSlop = false
        var hadMultiTouch = false
        var inPinchNow = false
        var isCrosshairScrub = false

        var pinchIdA: PointerId? = null
        var pinchIdB: PointerId? = null
        var pinchStartSpan = 1f
        var pinchStartVisStart = bridge.viewport.visStart
        var pinchStartVisCount = bridge.viewport.visCount
        var pinchFirstBarTime = candlesAtDown.first().time
        var pinchStartAnchorFracX = 0.5

        var panStartPos = downPos
        var panStartVisStart = bridge.viewport.visStart
        var panFirstBarTime = candlesAtDown.first().time
        var prevSinglePos = downPos
        var prevMoveMs = down.uptimeMillis
        var lastUpMs = down.uptimeMillis
        var velX = 0f

        val longPressJob = bridge.scope.launch {
            delay(280L)
            if (!movedBeyondSlop && !hadMultiTouch) {
                isCrosshairScrub = true
                bridge.haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                val liveCandles = bridge.getCandles()
                val livePlotW = size.width.toFloat().coerceAtLeast(1f)
                if (liveCandles.isNotEmpty()) {
                    val idx = xToBarIdx(downPos.x, livePlotW, liveCandles.size)
                    bridge.onSetCrosshair(idx, liveCandles[idx].close)
                }
            }
        }

        try {
            while (true) {
                val event = awaitPointerEvent()
                val pressed = event.changes.filter { it.pressed }
                if (pressed.isEmpty()) {
                    lastUpMs = event.changes.maxOfOrNull { it.uptimeMillis } ?: prevMoveMs
                    break
                }

                val liveCandles = bridge.getCandles()
                val liveN = liveCandles.size
                val livePlotW = size.width.toFloat().coerceAtLeast(1f)
                if (liveN <= 0) break

                if (pressed.size >= 2) {
                    longPressJob.cancel()
                    isCrosshairScrub = false

                    val existingA = pinchIdA?.let { id -> pressed.firstOrNull { it.id == id } }
                    val existingB = pinchIdB?.let { id -> pressed.firstOrNull { it.id == id } }
                    val pairChanged = !inPinchNow || existingA == null || existingB == null

                    val pA = if (pairChanged) pressed[0] else existingA
                    val pB = if (pairChanged) pressed[1] else existingB
                    val centroidX = (pA.position.x + pB.position.x) * 0.5f
                    val rawSpan = hypot(pB.position.x - pA.position.x, pB.position.y - pA.position.y)

                    if (pairChanged) {
                        if (rawSpan >= 24f) {
                            inPinchNow = true
                            hadMultiTouch = true
                            movedBeyondSlop = true
                            pinchIdA = pA.id
                            pinchIdB = pB.id
                            pinchStartSpan = rawSpan.coerceAtLeast(32f)
                            pinchStartVisStart = bridge.viewport.visStart
                            pinchStartVisCount = bridge.viewport.visCount
                            pinchFirstBarTime = liveCandles.first().time
                            pinchStartAnchorFracX = (centroidX / livePlotW).toDouble().coerceIn(0.0, 1.0)
                            bridge.onSetCrosshair(null, null)
                        }
                    } else if (rawSpan >= 20f) {
                        val (shift, nextFirstT) = resolvePrependShift(liveCandles, pinchFirstBarTime)
                        pinchStartVisStart += shift
                        pinchFirstBarTime = nextFirstT

                        val scaleX = (rawSpan / pinchStartSpan).toDouble().coerceIn(0.15, 8.0)
                        val curAnchorFracX = (centroidX / livePlotW).toDouble().coerceIn(-0.5, 1.5)
                        bridge.viewport.applyPinchTransform(
                            startVisStart = pinchStartVisStart,
                            startVisCount = pinchStartVisCount,
                            startAnchorFracX = pinchStartAnchorFracX,
                            curAnchorFracX = curAnchorFracX,
                            scaleX = scaleX,
                            candleCount = liveN,
                        )
                        bridge.onCheckBackfill(liveN)
                    }
                    pressed.forEach { if (it.positionChanged()) it.consume() }
                    continue
                }

                if (inPinchNow) {
                    inPinchNow = false
                    pinchIdA = null
                    pinchIdB = null
                    val rem = pressed[0]
                    panStartPos = rem.position
                    panStartVisStart = bridge.viewport.visStart
                    panFirstBarTime = liveCandles.first().time
                    prevSinglePos = rem.position
                    prevMoveMs = rem.uptimeMillis
                    velX = 0f
                    if (rem.positionChanged()) rem.consume()
                    continue
                }

                val change = pressed[0]
                val curPos = change.position
                val distFromDown = hypot(curPos.x - downPos.x, curPos.y - downPos.y)
                if (!movedBeyondSlop && distFromDown > bridge.touchSlopPx) {
                    movedBeyondSlop = true
                    longPressJob.cancel()
                    panStartPos = curPos
                    panStartVisStart = bridge.viewport.visStart
                    panFirstBarTime = liveCandles.first().time
                    prevSinglePos = curPos
                    prevMoveMs = change.uptimeMillis
                    velX = 0f
                }

                if (isCrosshairScrub) {
                    val idx = xToBarIdx(curPos.x, livePlotW, liveN)
                    bridge.onSetCrosshair(idx, liveCandles[idx].close)
                    if (change.positionChanged()) change.consume()
                    continue
                }

                if (movedBeyondSlop) {
                    val (shift, nextFirstT) = resolvePrependShift(liveCandles, panFirstBarTime)
                    panStartVisStart += shift
                    panFirstBarTime = nextFirstT

                    val stepDx = curPos.x - prevSinglePos.x
                    val nowMs = change.uptimeMillis
                    val dtMs = nowMs - prevMoveMs
                    if (dtMs > 0L) {
                        val instVel = stepDx / (dtMs / 1000f)
                        velX = velX * 0.6f + instVel * 0.4f
                        prevMoveMs = nowMs
                        prevSinglePos = curPos
                    } else if (stepDx != 0f) {
                        prevSinglePos = curPos
                    }

                    bridge.onSetCrosshair(null, null)
                    bridge.viewport.applyPanFromBaseline(
                        startVisStart = panStartVisStart,
                        totalDeltaXPx = curPos.x - panStartPos.x,
                        plotWidthPx = livePlotW,
                        candleCount = liveN,
                    )
                    bridge.onCheckBackfill(liveN)
                    if (change.positionChanged()) change.consume()
                }
            }
        } finally {
            longPressJob.cancel()
            bridge.gestureActiveRef[0] = false
        }

        if (movedBeyondSlop && !hadMultiTouch && !isCrosshairScrub) {
            if ((lastUpMs - prevMoveMs) <= 100L) {
                bridge.onStartKineticFling(velX)
            }
            return@awaitEachGesture
        }

        if (!movedBeyondSlop && !hadMultiTouch && !isCrosshairScrub) {
            val isDoubleTap = (lastUpMs - lastTapMs) < 300L &&
                hypot(downPos.x - lastTapPos.x, downPos.y - lastTapPos.y) < 90f

            if (isDoubleTap) {
                lastTapMs = -10_000L
                bridge.haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                bridge.viewport.fitToLatest(bridge.getCandles().size)
                bridge.onSetCrosshair(null, null)
                bridge.onClearSelection()
            } else {
                lastTapMs = lastUpMs
                lastTapPos = downPos
                if (bridge.getCrosshairIdx() != null) {
                    bridge.onSetCrosshair(null, null)
                } else {
                    bridge.onClearSelection()
                }
            }
        }
    }
}
