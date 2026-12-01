package com.omacharts.android.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.dp
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], application = android.app.Application::class)
class OscillatorPaneLayoutTest {

    @get:Rule
    val composeRule = createComposeRule()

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
}
