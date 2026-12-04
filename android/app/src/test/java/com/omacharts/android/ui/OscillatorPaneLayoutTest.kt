package com.omacharts.android.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pinch
import androidx.compose.ui.unit.dp
import com.omacharts.android.data.CandleDto
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import kotlin.math.abs

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], application = android.app.Application::class)
class OscillatorPaneLayoutTest {

    @get:Rule
    val composeRule = createComposeRule()

    private fun syntheticCandles(count: Int = 250): List<CandleDto> =
        List(count) { i ->
            val p = 100.0 + i * 0.25
            CandleDto(
                time = 1_700_000_000L + i * 3600L,
                open = p,
                high = p + 1.0,
                low = p - 1.0,
                close = p + 0.5,
                volume = 1000.0,
            )
        }

    @Test
    fun oscillatorHeaderAndActionIconsNeverOverlapPlotCanvas() {
        val cache = ChartDrawCache()
        composeRule.setContent {
            OscillatorPaneRow(
                title = "VMC Cipher B",
                palette = paletteFor(OmaThemePreset.LAVENDER_PLUM),
                drawCache = cache,
                modifier = Modifier.size(360.dp, 180.dp),
                axisTicks = listOf(
                    OscillatorAxisTick(0.06f, "+100"),
                    OscillatorAxisTick(0.24f, "+60"),
                    OscillatorAxisTick(0.50f, "0"),
                    OscillatorAxisTick(0.76f, "-60"),
                ),
                onSettings = {},
                onClose = {},
            ) {
                Canvas(modifier = Modifier.fillMaxSize().testTag("osc_plot_canvas")) {}
            }
        }

        val plotBounds = composeRule.onNodeWithTag("osc_plot_canvas").getUnclippedBoundsInRoot()
        val titleBounds = composeRule.onNodeWithText("VMC Cipher B").getUnclippedBoundsInRoot()
        val settingsBounds = composeRule.onNodeWithContentDescription("Settings").getUnclippedBoundsInRoot()
        val closeBounds = composeRule.onNodeWithContentDescription("Remove").getUnclippedBoundsInRoot()

        assertTrue(
            "Title bottom (${titleBounds.bottom}) must stay above plot canvas top (${plotBounds.top})",
            titleBounds.bottom <= plotBounds.top,
        )
        assertTrue(
            "Settings icon bottom (${settingsBounds.bottom}) must stay above plot canvas top (${plotBounds.top})",
            settingsBounds.bottom <= plotBounds.top,
        )
        assertTrue(
            "Close icon bottom (${closeBounds.bottom}) must stay above plot canvas top (${plotBounds.top})",
            closeBounds.bottom <= plotBounds.top,
        )
    }

    @Test
    fun horizontalDragOnOscillatorPansViewportAndTriggersFlingAndBackfill() {
        val cache = ChartDrawCache()
        val candles = syntheticCandles(250)
        val viewport = ChartViewportState().apply {
            visStart = 100.0
            visCount = 100.0
        }
        val gestureActiveRef = BooleanArray(1)
        var backfillChecks = 0
        var lastFlingVel = 0f

        composeRule.setContent {
            val scope = rememberCoroutineScope()
            val haptic = LocalHapticFeedback.current
            val density = LocalDensity.current
            val bridge = OscillatorGestureBridge(
                scope = scope,
                haptic = haptic,
                viewport = viewport,
                gestureActiveRef = gestureActiveRef,
                touchSlopPx = with(density) { 10.dp.toPx() },
                getCandles = { candles },
                getCrosshairIdx = { null },
                onCancelFling = {},
                onDismissFlyout = {},
                onCheckBackfill = { backfillChecks++ },
                onSetCrosshair = { _, _ -> },
                onClearSelection = {},
                onStartKineticFling = { lastFlingVel = it },
            )
            OscillatorPaneRow(
                title = "VMC Cipher B",
                palette = paletteFor(OmaThemePreset.LAVENDER_PLUM),
                drawCache = cache,
                modifier = Modifier.size(360.dp, 180.dp),
                axisTicks = emptyList(),
                viewport = viewport,
                gestureBridge = bridge,
                onSettings = {},
                onClose = {},
            ) {
                Canvas(modifier = Modifier.fillMaxSize().testTag("osc_plot_canvas")) {}
            }
        }

        // Drag right -> pans viewport backward into older bars (visStart decreases)
        composeRule.onNodeWithTag("osc_plot_canvas").performTouchInput {
            down(Offset(40f, centerY))
            advanceEventTime(16L)
            moveTo(Offset(80f, centerY))
            advanceEventTime(16L)
            moveTo(Offset(140f, centerY))
            advanceEventTime(16L)
            moveTo(Offset(200f, centerY))
            advanceEventTime(16L)
            up()
        }
        composeRule.waitForIdle()

        assertTrue("Dragging right should decrease visStart (got ${viewport.visStart})", viewport.visStart < 90.0)
        assertTrue("Dragging right should report positive fling velocity (got $lastFlingVel)", lastFlingVel > 0f)
        assertTrue("Dragging should check left-edge history backfill", backfillChecks > 0)
        assertFalse("gestureActiveRef must clear after finger lift", gestureActiveRef[0])

        val afterRightDrag = viewport.visStart
        lastFlingVel = 0f

        // Drag left -> pans viewport forward toward newer bars (visStart increases)
        composeRule.onNodeWithTag("osc_plot_canvas").performTouchInput {
            down(Offset(200f, centerY))
            advanceEventTime(16L)
            moveTo(Offset(150f, centerY))
            advanceEventTime(16L)
            moveTo(Offset(90f, centerY))
            advanceEventTime(16L)
            moveTo(Offset(40f, centerY))
            advanceEventTime(16L)
            up()
        }
        composeRule.waitForIdle()

        assertTrue(
            "Dragging left should increase visStart (before=$afterRightDrag, after=${viewport.visStart})",
            viewport.visStart > afterRightDrag + 10.0,
        )
        assertTrue("Dragging left should report negative fling velocity (got $lastFlingVel)", lastFlingVel < 0f)
    }

    @Test
    fun twoFingerPinchSpreadAndCompressZoomsOscillatorViewportAroundCentroid() {
        val cache = ChartDrawCache()
        val candles = syntheticCandles(250)
        val viewport = ChartViewportState().apply {
            visStart = 100.0
            visCount = 100.0
        }
        val gestureActiveRef = BooleanArray(1)
        var flingCalls = 0

        composeRule.setContent {
            val scope = rememberCoroutineScope()
            val haptic = LocalHapticFeedback.current
            val density = LocalDensity.current
            val bridge = OscillatorGestureBridge(
                scope = scope,
                haptic = haptic,
                viewport = viewport,
                gestureActiveRef = gestureActiveRef,
                touchSlopPx = with(density) { 10.dp.toPx() },
                getCandles = { candles },
                getCrosshairIdx = { null },
                onCancelFling = {},
                onDismissFlyout = {},
                onCheckBackfill = {},
                onSetCrosshair = { _, _ -> },
                onClearSelection = {},
                onStartKineticFling = { flingCalls++ },
            )
            OscillatorPaneRow(
                title = "VMC Cipher B",
                palette = paletteFor(OmaThemePreset.LAVENDER_PLUM),
                drawCache = cache,
                modifier = Modifier.size(360.dp, 180.dp),
                axisTicks = emptyList(),
                viewport = viewport,
                gestureBridge = bridge,
                onSettings = {},
                onClose = {},
            ) {
                Canvas(modifier = Modifier.fillMaxSize().testTag("osc_plot_canvas")) {}
            }
        }

        // Spread two fingers symmetrically around center -> zoom IN (visCount decreases, center bar stays anchored)
        val initialCenterIdx = viewport.visStart + viewport.visCount * 0.5
        composeRule.onNodeWithTag("osc_plot_canvas").performTouchInput {
            val cy = centerY
            val cx = centerX
            pinch(
                start0 = Offset(cx - 30f, cy),
                end0 = Offset(cx - 100f, cy),
                start1 = Offset(cx + 30f, cy),
                end1 = Offset(cx + 100f, cy),
                durationMillis = 200L,
            )
        }
        composeRule.waitForIdle()

        val zoomedInCount = viewport.visCount
        val afterSpreadCenterIdx = viewport.visStart + viewport.visCount * 0.5
        assertTrue("Spreading two fingers must zoom in (visCount=$zoomedInCount)", zoomedInCount < 60.0)
        assertTrue(
            "Symmetric pinch must keep center bar anchored (before=$initialCenterIdx, after=$afterSpreadCenterIdx)",
            abs(afterSpreadCenterIdx - initialCenterIdx) < 3.0,
        )
        assertEquals("Pinch release must not launch a ghost fling", 0, flingCalls)
        assertFalse("gestureActiveRef must clear after pinch", gestureActiveRef[0])

        // Compress two fingers -> zoom OUT (visCount increases)
        composeRule.onNodeWithTag("osc_plot_canvas").performTouchInput {
            val cy = centerY
            val cx = centerX
            pinch(
                start0 = Offset(cx - 100f, cy),
                end0 = Offset(cx - 30f, cy),
                start1 = Offset(cx + 100f, cy),
                end1 = Offset(cx + 30f, cy),
                durationMillis = 200L,
            )
        }
        composeRule.waitForIdle()

        assertTrue(
            "Compressing two fingers must zoom out (before=$zoomedInCount, after=${viewport.visCount})",
            viewport.visCount > zoomedInCount * 1.5,
        )
    }

    @Test
    fun doubleTapFitsViewportAndHeaderActionsStayClickable() {
        val cache = ChartDrawCache()
        val candles = syntheticCandles(250)
        val viewport = ChartViewportState().apply {
            visStart = 20.0
            visCount = 40.0
        }
        val gestureActiveRef = BooleanArray(1)
        var crosshairIdx: Int? = 35
        var settingsClicks = 0
        var closeClicks = 0

        composeRule.setContent {
            val scope = rememberCoroutineScope()
            val haptic = LocalHapticFeedback.current
            val density = LocalDensity.current
            val bridge = OscillatorGestureBridge(
                scope = scope,
                haptic = haptic,
                viewport = viewport,
                gestureActiveRef = gestureActiveRef,
                touchSlopPx = with(density) { 10.dp.toPx() },
                getCandles = { candles },
                getCrosshairIdx = { crosshairIdx },
                onCancelFling = {},
                onDismissFlyout = {},
                onCheckBackfill = {},
                onSetCrosshair = { idx, _ -> crosshairIdx = idx },
                onClearSelection = {},
                onStartKineticFling = {},
            )
            OscillatorPaneRow(
                title = "RSI (14)",
                palette = paletteFor(OmaThemePreset.LAVENDER_PLUM),
                drawCache = cache,
                modifier = Modifier.size(360.dp, 180.dp),
                axisTicks = emptyList(),
                viewport = viewport,
                crosshairIdx = crosshairIdx,
                gestureBridge = bridge,
                onSettings = { settingsClicks++ },
                onClose = { closeClicks++ },
            ) {
                Canvas(modifier = Modifier.fillMaxSize().testTag("osc_plot_canvas")) {}
            }
        }

        // Double-tap oscillator plot canvas -> fits to latest & clears crosshair
        composeRule.onNodeWithTag("osc_plot_canvas").performTouchInput {
            down(center)
            advanceEventTime(20L)
            up()
            advanceEventTime(100L)
            down(center)
            advanceEventTime(20L)
            up()
        }
        composeRule.waitForIdle()

        val expected = ChartViewportState().apply { fitToLatest(candles.size) }
        assertEquals(expected.visCount, viewport.visCount, 1e-6)
        assertEquals(expected.visStart, viewport.visStart, 1e-6)
        assertNull("Double-tap should clear active crosshair", crosshairIdx)

        // Header actions remain crisp and unaffected by plot gesture handler
        composeRule.onNodeWithContentDescription("Settings").performClick()
        composeRule.onNodeWithContentDescription("Remove").performClick()
        assertEquals(1, settingsClicks)
        assertEquals(1, closeClicks)
    }
}
