package com.omacharts.android.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlin.math.max
import kotlin.math.min

val OmaJson = Json {
    ignoreUnknownKeys = true
    isLenient = true
    coerceInputValues = true
    encodeDefaults = true
}

enum class CandleStyleMode(val label: String, val shortLabel: String) {
    CANDLES("Candles", "Candles"),
    HEIKIN_ASHI("Heikin Ashi", "HA"),
    HOLLOW("Hollow Candles", "Hollow"),
    LINE("Line", "Line");

    fun next(): CandleStyleMode = entries[(ordinal + 1) % entries.size]
}

enum class StrikePriceSource(val param: String, val label: String) {
    MARK("mark", "MARK"),
    LAST("last", "LAST"),
    INDEX("index", "IDX");

    fun next(): StrikePriceSource = entries[(ordinal + 1) % entries.size]
}

enum class MagnetMode(val label: String, val shortLabel: String) {
    OFF("Off", "Mag Off"),
    WEAK("Weak", "Mag Weak"),
    STRONG("Strong", "Mag Strong");

    fun next(): MagnetMode = entries[(ordinal + 1) % entries.size]
}

enum class MobileDrawingTool(val kind: String, val label: String, val group: String) {
    CURSOR("cursor", "Crosshair", "Cursor"),
    TRENDLINE("trendline", "Trend Line", "Lines"),
    RAY("ray", "Ray", "Lines"),
    EXTENDED("extended", "Extended Line", "Lines"),
    HLINE("h-line", "Horizontal Line", "Lines"),
    HRAY("h-ray", "Horizontal Ray", "Lines"),
    VLINE("v-line", "Vertical Line", "Lines"),
    CHANNEL("channel", "Parallel Channel", "Shapes"),
    FIB("fib", "Fib Retracement", "Fib & Risk"),
    RECT("rect", "Rectangle / Zone", "Shapes"),
    LONG_POS("long-pos", "Long Position", "Fib & Risk"),
    SHORT_POS("short-pos", "Short Position", "Fib & Risk"),
    MEASURE("measure", "Measure", "Measure"),
    BRUSH("brush", "Brush", "Annotate"),
    TEXT("text", "Text Note", "Annotate");
}

// ==================== WATCHLIST & MARKET DTOs ====================

@Serializable
data class TickerSnapshotDto(
    @SerialName("market_key") val marketKey: String,
    val provider: String = "strike",
    val symbol: String,
    @SerialName("display_name") val displayName: String = "",
    @SerialName("last_price") val lastPrice: Double = 0.0,
    @SerialName("open_24h") val open24h: Double = 0.0,
    @SerialName("high_24h") val high24h: Double = 0.0,
    @SerialName("low_24h") val low24h: Double = 0.0,
    @SerialName("change_24h") val change24h: Double = 0.0,
    @SerialName("change_pct_24h") val changePct24h: Double = 0.0,
    @SerialName("quote_volume_24h") val quoteVolume24h: Double = 0.0,
    @SerialName("price_decimals") val priceDecimals: Int = 4,
    @SerialName("badge_color") val badgeColor: String = "#A855F7",
    @SerialName("updated_at_sec") val updatedAtSec: Long = 0L,
)

@Serializable
data class MarketInfoDto(
    val provider: String,
    val symbol: String,
    @SerialName("base_asset") val baseAsset: String = "",
    @SerialName("display_name") val displayName: String = "",
    @SerialName("asset_class") val assetClass: String = "",
    @SerialName("price_decimals") val priceDecimals: Int = 4,
    @SerialName("badge_color") val badgeColor: String = "#A855F7",
) {
    val marketKey: String get() = "$provider:$symbol"
}

@Serializable
data class CandleDto(
    val time: Long,
    val open: Double,
    val high: Double,
    val low: Double,
    val close: Double,
    val volume: Double = 0.0,
    @SerialName("taker_buy_volume") val takerBuyVolume: Double = 0.0,
    @SerialName("global_volume") val globalVolume: Double? = null,
)

/**
 * Computes Heikin-Ashi candles lazily on Android only when [CandleStyleMode.HEIKIN_ASHI] is active,
 * matching `omacharts_core::types::compute_heikin_ashi` 1:1 while halving FFI JSON payloads.
 */
fun computeHeikinAshi(candles: List<CandleDto>): List<CandleDto> {
    if (candles.isEmpty()) return emptyList()
    val out = ArrayList<CandleDto>(candles.size)
    var prevOpen = 0.0
    var prevClose = 0.0
    for (i in candles.indices) {
        val c = candles[i]
        val haClose = (c.open + c.high + c.low + c.close) * 0.25
        val haOpen = if (i == 0) (c.open + c.close) * 0.5 else (prevOpen + prevClose) * 0.5
        val haHigh = max(c.high, max(haOpen, haClose))
        val haLow = min(c.low, min(haOpen, haClose))
        out.add(
            CandleDto(
                time = c.time,
                open = haOpen,
                high = haHigh,
                low = haLow,
                close = haClose,
                volume = c.volume,
                takerBuyVolume = c.takerBuyVolume,
                globalVolume = c.globalVolume,
            ),
        )
        prevOpen = haOpen
        prevClose = haClose
    }
    return out
}

@Serializable
data class ChartBundleDto(
    @SerialName("market_key") val marketKey: String = "",
    val provider: String = "strike",
    @SerialName("display_name") val displayName: String = "",
    val timeframe: String = "15m",
    @SerialName("price_type") val priceType: String = "mark",
    @SerialName("price_decimals") val priceDecimals: Int = 4,
    @SerialName("tick_size") val tickSize: Double = 0.0001,
    @SerialName("bar_step_sec") val barStepSec: Long = 900L,
    @SerialName("next_bar_close_sec") val nextBarCloseSec: Long = 0L,
    val candles: List<CandleDto> = emptyList(),
    @SerialName("heikin_ashi") val heikinAshi: List<CandleDto> = emptyList(),
    val indicators: IndicatorConfigDto = IndicatorConfigDto(),
    val emas: List<NamedSeriesDto> = emptyList(),
    val smas: List<NamedSeriesDto> = emptyList(),
    val bollinger: BollingerDto = BollingerDto(),
    val vwap: VwapDto = VwapDto(),
    val supertrend: SupertrendDto = SupertrendDto(),
    val ichimoku: IchimokuDto = IchimokuDto(),
    val psar: List<PsarPointDto?> = emptyList(),
    val keltner: KeltnerDto = KeltnerDto(),
    val vmc: VmcResultDto = VmcResultDto(),
    @SerialName("rsi_pane") val rsiPane: RsiPaneDto = RsiPaneDto(),
    val macd: MacdDto = MacdDto(),
    @SerialName("stoch_rsi") val stochRsi: StochRsiDto = StochRsiDto(),
    val squeeze: SqueezeDto = SqueezeDto(),
    val atr: List<Double?> = emptyList(),
    val adx: AdxDto = AdxDto(),
    val cvd: CvdDto = CvdDto(),
    val drawings: List<DrawingDto> = emptyList(),
    val alerts: List<PriceAlertDto> = emptyList(),
    @SerialName("alert_logs") val alertLogs: List<AlertTriggerLogDto> = emptyList(),
    @SerialName("triggered_alerts") val triggeredAlerts: List<AlertTriggerLogDto> = emptyList(),
    @SerialName("theme_preset") val themePreset: String = "lavender-plum",
    @SerialName("custom_accent") val customAccent: String? = null,
)

@Serializable
data class SyncResultDto(
    val ok: Boolean = false,
    val serverTime: Long = 0L,
    val error: String? = null,
)
