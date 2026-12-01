package com.omacharts.android.data

import com.omacharts.android.ui.ChartProjection
import com.omacharts.android.ui.computePriceAxisTicks
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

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
}
