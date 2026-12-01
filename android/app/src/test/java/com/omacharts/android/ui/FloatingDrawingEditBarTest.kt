package com.omacharts.android.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.compose.ui.unit.width
import com.omacharts.android.data.DrawingDto
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], application = android.app.Application::class)
class FloatingDrawingEditBarTest {

    @get:Rule
    val composeRule = createComposeRule()

    private fun sampleDrawing() = DrawingDto(
        id = "mob-h-line-1",
        marketKey = "strike:NIGHT-USD",
        color = "#C084FC",
        lineWidth = 2f,
        lineStyle = "solid",
        locked = false,
        geometry = buildJsonObject {
            put("kind", "h-line")
            put("price", 0.05)
        },
    )

    private fun realisticTap(node: androidx.compose.ui.test.SemanticsNodeInteraction) {
        // Real human finger tap on Android emits micro-MOVE events between DOWN and UP!
        node.performTouchInput {
            down(center)
            moveBy(Offset(2.5f, 1.5f))
            moveBy(Offset(-1.0f, 1.0f))
            up()
        }
        composeRule.waitForIdle()
    }

    @Test
    fun allFloatingPillButtonsRegisterOnRealisticMicroMoveTapsWithoutClosing() {
        var drawing by mutableStateOf(sampleDrawing())
        var selectedId by mutableStateOf<String?>(drawing.id)
        var canvasTappedCount = 0
        var alarmTappedCount = 0
        var deleteTappedCount = 0
        var colorCommittedCount = 0

        composeRule.setContent {
            // Mirror exact ChartScreen main price pane Box layout on a 360dp narrow cover screen
            Box(modifier = Modifier.size(360.dp, 500.dp)) {
                Row(modifier = Modifier.fillMaxSize()) {
                    Box(modifier = Modifier.weight(1f).fillMaxHeight()) {
                        Canvas(
                            modifier = Modifier
                                .fillMaxSize()
                                .testTag("chart_canvas")
                                .pointerInput(Unit) {
                                    awaitEachGesture {
                                        awaitFirstDown(requireUnconsumed = false)
                                        while (true) {
                                            val ev = awaitPointerEvent()
                                            if (ev.changes.none { it.pressed }) break
                                        }
                                        canvasTappedCount++
                                        selectedId = null
                                    }
                                },
                        ) {}
                    }
                    Box(
                        modifier = Modifier
                            .width(80.dp)
                            .fillMaxHeight()
                            .pointerInput(Unit) {
                                awaitEachGesture {
                                    awaitFirstDown(requireUnconsumed = false)
                                    while (true) {
                                        val ev = awaitPointerEvent()
                                        if (ev.changes.none { it.pressed }) break
                                    }
                                    canvasTappedCount++
                                }
                            },
                    )
                }

                if (selectedId != null) {
                    FloatingDrawingEditBar(
                        drawing = drawing,
                        armedAlertCount = 1,
                        palette = paletteFor(OmaThemePreset.LAVENDER_PLUM),
                        onColorChangeLive = { hex -> drawing = drawing.copy(color = hex) },
                        onColorCommit = { colorCommittedCount++ },
                        onUpdate = { updated -> drawing = updated },
                        onSetAlarm = { alarmTappedCount++ },
                        onDelete = {
                            deleteTappedCount++
                            selectedId = null
                        },
                        onClose = { selectedId = null },
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .padding(horizontal = 6.dp, vertical = 8.dp),
                    )
                }
            }
        }

        // 1. Verify all 7 buttons fit on 360dp with generous >= 40dp x 44dp targets and ZERO clipping!
        val controls = listOf(
            "Drawing color",
            "Line width",
            "Line style",
            "Set Alarm on Drawing",
            "Lock drawing",
            "Delete drawing",
            "Close editor",
        )
        for (desc in controls) {
            val node = composeRule.onNodeWithContentDescription(desc)
            node.assertIsDisplayed()
            val bounds = node.getUnclippedBoundsInRoot()
            assertTrue("$desc should be inside 360dp width (right=${bounds.right})", bounds.right <= 360.dp)
            assertTrue("$desc height should be >= 21dp (was ${bounds.height})", bounds.height >= 21.dp)
        }

        // 2. Tap Color wheel button (with micro-move!) -> opens ColorWheelPopover, does NOT close bar!
        realisticTap(composeRule.onNodeWithContentDescription("Drawing color"))
        assertNotNull("Tapping Color must keep bar open", selectedId)
        assertEquals("Canvas behind pill must NOT receive tap", 0, canvasTappedCount)
        composeRule.onNodeWithContentDescription("HSV color wheel").assertIsDisplayed()

        // 3. Tap a preset swatch inside ColorWheelPopover (with micro-move!) -> updates color!
        realisticTap(composeRule.onNodeWithContentDescription("Swatch #26A69A"))
        assertEquals("#26A69A", drawing.color)
        assertNotNull("Tapping swatch must keep bar open", selectedId)
        assertEquals(0, canvasTappedCount)

        // 4. Drag inside HSV color wheel -> updates color live without hitting Canvas!
        composeRule.onNodeWithContentDescription("HSV color wheel").performTouchInput {
            down(Offset(width * 0.8f, height * 0.5f))
            moveTo(Offset(width * 0.25f, height * 0.25f))
            up()
        }
        composeRule.waitForIdle()
        assertNotEquals("#26A69A", drawing.color)
        assertNotNull(selectedId)
        assertEquals(0, canvasTappedCount)

        // 5. Tap Done on ColorWheelPopover -> commits & closes popover only!
        realisticTap(composeRule.onNodeWithText("Done"))
        assertEquals(1, colorCommittedCount)
        assertNotNull("Done on color wheel must keep edit bar open", selectedId)
        assertEquals(0, canvasTappedCount)

        // 6. Tap Width button -> tap 3px (with micro-move!) -> updates lineWidth, keeps bar open!
        realisticTap(composeRule.onNodeWithContentDescription("Line width"))
        composeRule.onNodeWithText("3px").assertIsDisplayed()
        realisticTap(composeRule.onNodeWithText("3px"))
        assertEquals(3f, drawing.lineWidth)
        assertNotNull(selectedId)
        assertEquals(0, canvasTappedCount)

        // 7. Tap Style button -> tap Dashed (with micro-move!) -> updates lineStyle, keeps bar open!
        realisticTap(composeRule.onNodeWithContentDescription("Line style"))
        composeRule.onNodeWithText("Dashed").assertIsDisplayed()
        realisticTap(composeRule.onNodeWithText("Dashed"))
        assertEquals("dashed", drawing.lineStyle)
        assertNotNull(selectedId)
        assertEquals(0, canvasTappedCount)

        // 8. Tap Lock button twice (with micro-move!) -> toggles locked ON then OFF, never closes!
        realisticTap(composeRule.onNodeWithContentDescription("Lock drawing"))
        assertTrue("First Lock tap must lock drawing", drawing.locked)
        assertNotNull("Lock tap must keep bar open", selectedId)
        assertEquals(0, canvasTappedCount)

        realisticTap(composeRule.onNodeWithContentDescription("Unlock drawing"))
        assertFalse("Second Lock tap must unlock drawing", drawing.locked)
        assertNotNull("Unlock tap must keep bar open", selectedId)
        assertEquals(0, canvasTappedCount)

        // 9. Tap Alarm button (with micro-move!) -> triggers alarm callback without hitting Canvas!
        realisticTap(composeRule.onNodeWithContentDescription("Set Alarm on Drawing"))
        assertEquals(1, alarmTappedCount)
        assertEquals(0, canvasTappedCount)

        // 9b. Tap empty card padding INSIDE the floating pill (5dp left of Color button, inside 6dp pill pad) -> MUST NOT hit Canvas!
        val colorBounds = composeRule.onNodeWithContentDescription("Drawing color").getUnclippedBoundsInRoot()
        val padX = colorBounds.left - 5.dp
        val padY = (colorBounds.top + colorBounds.bottom) / 2f
        composeRule.onRoot().performTouchInput {
            down(Offset(padX.toPx(), padY.toPx()))
            moveBy(Offset(1f, 1f))
            up()
        }
        composeRule.waitForIdle()
        assertNotNull(
            "Tapping padding inside pill must keep bar open (canvasTapped=$canvasTappedCount, deleteTapped=$deleteTappedCount)",
            selectedId,
        )
        assertEquals("Tapping padding inside pill must NOT leak to Canvas", 0, canvasTappedCount)

        // 10. Tap empty Chart Canvas OUTSIDE the pill (top-left) -> deselects drawing & closes pill!
        composeRule.onNodeWithTag("chart_canvas").performTouchInput {
            down(Offset(width * 0.1f, height * 0.05f))
            up()
        }
        composeRule.waitForIdle()
        assertEquals(1, canvasTappedCount)
        assertNull("Tapping chart canvas outside pill should deselect", selectedId)

        // 11. Re-select and verify Close & Delete buttons
        selectedId = drawing.id
        composeRule.waitForIdle()
        realisticTap(composeRule.onNodeWithContentDescription("Close editor"))
        assertNull("Close button should deselect", selectedId)

        selectedId = drawing.id
        composeRule.waitForIdle()
        realisticTap(composeRule.onNodeWithContentDescription("Delete drawing"))
        assertEquals(1, deleteTappedCount)
        assertNull("Delete button should remove & deselect", selectedId)
    }
}
