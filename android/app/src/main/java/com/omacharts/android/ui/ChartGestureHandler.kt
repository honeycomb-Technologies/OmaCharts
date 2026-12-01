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
)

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
                        val curFirstT = liveCandles.first().time
                        if (curFirstT != pinchFirstBarTime && pinchFirstBarTime > 0L) {
                            val shift = liveCandles.indexOfFirst { it.time >= pinchFirstBarTime }.coerceAtLeast(0)
                            pinchStartVisStart += shift.toDouble()
                            pinchFirstBarTime = curFirstT
                        }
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
