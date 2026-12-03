package com.omacharts.android.data

import com.omacharts.android.ui.ChartProjection
import com.omacharts.android.ui.computePriceAxisTicks
import com.omacharts.android.ui.contrastInkArgb
import com.omacharts.android.ui.extractHorizontalLineAxisTags
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.abs
import kotlin.math.sin

class ChartCoreMathTest {

    @Test
    fun computeHeikinAshiMatchesExactFormula() {
        val candles = listOf(
            CandleDto(time = 1000L, open = 10.0, high = 12.0, low = 9.0, close = 11.0, volume = 500.0),
            CandleDto(time = 1900L, open = 11.0, high = 14.0, low = 10.5, close = 13.5, volume = 700.0),
        )
        val ha = computeHeikinAshi(candles)
        assertEquals(2, ha.size)
        // Bar 0: haOpen = (10 + 11) / 2 = 10.5, haClose = (10 + 12 + 9 + 11) / 4 = 10.5
        assertEquals(10.5, ha[0].open, 1e-9)
        assertEquals(10.5, ha[0].close, 1e-9)
        assertEquals(12.0, ha[0].high, 1e-9)
        assertEquals(9.0, ha[0].low, 1e-9)
        // Bar 1: haOpen = (10.5 + 10.5) / 2 = 10.5, haClose = (11 + 14 + 10.5 + 13.5) / 4 = 12.25
        assertEquals(10.5, ha[1].open, 1e-9)
        assertEquals(12.25, ha[1].close, 1e-9)
        assertEquals(14.0, ha[1].high, 1e-9)
        assertEquals(10.5, ha[1].low, 1e-9)
    }

    @Test
    fun computePriceAxisTicksProducesEvenTradingViewLevels() {
        val candles = (0..40).map { i ->
            val p = 0.049 + i * 0.0002
            CandleDto(time = 1_700_000_000L + i * 900L, open = p, high = p + 0.0005, low = p - 0.0005, close = p)
        }
        val proj = ChartProjection(
            plotW = 900f,
            plotH = 1200f,
            visStart = 0.0,
            visCount = 40.0,
            pMin = 0.048,
            pMax = 0.058,
            logScale = false,
            candles = candles,
            stepSec = 900L,
        )
        val ticks = computePriceAxisTicks(proj, plotHeightDp = 400f, decimals = 5, tickSize = 0.00001)
        assertTrue("Expected at least 6 evenly spaced price ticks, got ${ticks.size}", ticks.size >= 6)
        assertTrue("Expected at least one major bold level (e.g. 0.05000 / 0.05500)", ticks.any { it.isMajor })
        // Linear projection round-trip check
        val midY = proj.priceToY(0.053)
        assertEquals(0.053, proj.yToPrice(midY), 1e-9)
    }

    @Test
    fun logScaleProjectionRoundTripsAccurately() {
        val candles = listOf(CandleDto(time = 1000L, open = 100.0, high = 200.0, low = 50.0, close = 150.0))
        val proj = ChartProjection(
            plotW = 600f,
            plotH = 600f,
            visStart = 0.0,
            visCount = 10.0,
            pMin = 50.0,
            pMax = 500.0,
            logScale = true,
            candles = candles,
            stepSec = 900L,
        )
        val y = proj.priceToY(158.113883)
        assertEquals(158.113883, proj.yToPrice(y), 1e-4)
    }

    @Test
    fun formattersAndMarketDecimalsStayConsistent() {
        assertEquals(6, defaultDecimalsForMarket("strike:NIGHT-USD"))
        assertEquals(5, defaultDecimalsForMarket("strike:ADA-USD"))
        assertEquals(1, defaultDecimalsForMarket("strike:BTC-USD"))
        assertEquals("0.052600", formatPrice(0.0526, 6))
        assertEquals("+2.50%", formatSignedPct(2.5))
    }

    @Test
    fun vrvpWorldAnchoredBinsStayStableAcrossPansAndTicksPerRow() {
        val candles = (0 until 160).map { i ->
            val base = 100.0 + sin(i * 0.14) * 8.0 + i * 0.05
            val close = base + sin(i * 0.5) * 1.8
            CandleDto(
                time = 1_790_000_000L + i * 900L,
                open = base,
                high = maxOf(base, close) + 1.2,
                low = minOf(base, close) - 1.2,
                close = close,
                volume = 1000.0 + (i % 7) * 250.0,
                takerBuyVolume = if (close >= base) 700.0 else 300.0,
                globalVolume = 5000.0 + (i % 5) * 500.0,
            )
        }
        val cfg = VrvpConfigDto() // defaults: number-of-rows, 24 rows, 70% VA
        assertEquals(24, cfg.rowCount)

        val vp1 = computeDynamicVrvp(candles, 20, 140, cfg, tickSize = 0.01)
        val vp2 = computeDynamicVrvp(candles, 22, 142, cfg, tickSize = 0.01)
        assertNotNull(vp1)
        assertNotNull(vp2)
        vp1!!
        vp2!!

        assertTrue(vp1.usedGlobalVolume)
        assertEquals(vp1.binStep, vp2.binStep, 1e-9)
        // World-anchored check: grid boundary lands on exact integer multiple of binStep
        val firstRatio = vp2.bins.first().priceLow / vp2.binStep
        assertEquals(0.0, abs(firstRatio - kotlin.math.round(firstRatio)), 1e-6)
        // Value Area encloses >= 70% of total volume
        val tot = vp1.bins.sumOf { it.totalVolume }
        val va = vp1.bins.filter { it.inValueArea }.sumOf { it.totalVolume }
        assertTrue(va / tot >= 0.70)
        assertTrue(vp1.vahPrice >= vp1.pocPrice && vp1.valPrice <= vp1.pocPrice)

        // Ticks Per Row mode locks binStep to exact ticksPerRow * tickSize
        val vpTicks = computeDynamicVrvp(
            candles,
            20,
            140,
            cfg.copy(rowsLayout = "ticks-per-row", ticksPerRow = 50),
            tickSize = 0.01,
        )!!
        assertEquals(0.50, vpTicks.binStep, 1e-9)

        // Partial global_volume coverage (<80%) stays stably on Native without flipping/mixing across pans
        val partial = candles.mapIndexed { idx, c ->
            if (idx < 80) c.copy(globalVolume = null) else c
        }
        val vpLeft = computeDynamicVrvp(partial, 0, 79, cfg, tickSize = 0.01)!!
        val vpRight = computeDynamicVrvp(partial, 80, 159, cfg, tickSize = 0.01)!!
        assertFalse(vpLeft.usedGlobalVolume)
        assertFalse(vpRight.usedGlobalVolume)
    }

    @Test
    fun extractHorizontalLineAxisTagsFiltersAndOrdersHLineAndHRayCleanly() {
        val candles = (0..40).map { i ->
            CandleDto(time = 1_700_000_000L + i * 3600L, open = 0.045, high = 0.055, low = 0.040, close = 0.046)
        }
        val proj = ChartProjection(
            plotW = 800f,
            plotH = 1000f,
            visStart = 0.0,
            visCount = 40.0,
            pMin = 0.038,
            pMax = 0.056,
            logScale = false,
            candles = candles,
            stepSec = 3600L,
        )
        val hlineSelected = DrawingDto(
            id = "h1",
            marketKey = "strike:NIGHT-USD",
            color = "#C084FC",
            geometry = buildJsonObject {
                put("kind", "h-line")
                put("price", 0.0525)
            },
        )
        val hlineUnselected = DrawingDto(
            id = "h2",
            marketKey = "strike:NIGHT-USD",
            color = "#7E22CE",
            geometry = buildJsonObject {
                put("kind", "h-line")
                put("price", 0.0447)
            },
        )
        val hrayVisible = DrawingDto(
            id = "r1",
            marketKey = "strike:NIGHT-USD",
            color = "#F59E0B",
            geometry = buildJsonObject {
                put("kind", "h-ray")
                putJsonObject("p1") {
                    put("time", candles[20].time)
                    put("price", 0.0467)
                }
            },
        )
        val hlineHidden = hlineUnselected.copy(id = "h-hidden", visible = false)
        val hlineOffscreen = DrawingDto(
            id = "h-off",
            marketKey = "strike:NIGHT-USD",
            color = "#C084FC",
            geometry = buildJsonObject {
                put("kind", "h-line")
                put("price", 0.0900)
            },
        )
        val trendline = DrawingDto(
            id = "t1",
            marketKey = "strike:NIGHT-USD",
            color = "#C084FC",
            geometry = buildJsonObject {
                put("kind", "trendline")
            },
        )

        val tags = extractHorizontalLineAxisTags(
            drawings = listOf(hlineSelected, hlineUnselected, hrayVisible, hlineHidden, hlineOffscreen, trendline),
            draftPreview = null,
            projection = proj,
            selectedDrawingId = "h1",
        )
        assertEquals(3, tags.size)
        assertEquals("h1", tags.last().id)
        assertTrue(tags.last().selected)
        assertEquals(0.0525, tags.last().price, 1e-9)

        // Luminance-aware foreground contrast check
        assertEquals(0xFF0B0E14.toInt(), contrastInkArgb(0xFFC084FC)) // bright lavender -> dark ink
        assertEquals(0xFF0B0E14.toInt(), contrastInkArgb(0xFFF59E0B)) // amber -> dark ink
        assertEquals(0xFFFFFFFF.toInt(), contrastInkArgb(0xFF7E22CE)) // deep purple -> white ink
        assertEquals(0xFFFFFFFF.toInt(), contrastInkArgb(0xFFEF4444)) // red -> white ink
    }
}
