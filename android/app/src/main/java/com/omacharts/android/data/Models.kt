package com.omacharts.android.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.text.DecimalFormat
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale
import java.util.TimeZone
import kotlin.math.abs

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
    @SerialName("global_volume") val globalVolume: Double? = null,
)

// ==================== FULL 18-INDICATOR CONFIG (1:1 WITH DESKTOP SQLITE) ====================

@Serializable
data class EmaConfigDto(
    val id: String = "ema-50",
    val period: Int = 50,
    val color: String = "#EF4444",
    @SerialName("line_width") val lineWidth: Float = 2.0f,
    val source: String = "close",
    val visible: Boolean = true,
)

@Serializable
data class SmaConfigDto(
    val id: String = "sma-20",
    val period: Int = 20,
    val color: String = "#F59E0B",
    @SerialName("line_width") val lineWidth: Float = 1.8f,
    val source: String = "close",
    val visible: Boolean = true,
)

@Serializable
data class BollingerConfigDto(
    val enabled: Boolean = false,
    val period: Int = 20,
    val mult: Double = 2.0,
    val color: String = "#A78BFA",
)

@Serializable
data class VwapConfigDto(
    val enabled: Boolean = false,
    @SerialName("show_bands") val showBands: Boolean = true,
    val color: String = "#F59E0B",
)

@Serializable
data class SupertrendConfigDto(
    val enabled: Boolean = false,
    @SerialName("atr_period") val atrPeriod: Int = 10,
    val factor: Double = 3.0,
)

@Serializable
data class IchimokuConfigDto(
    val enabled: Boolean = false,
    @SerialName("conversion_len") val conversionLen: Int = 9,
    @SerialName("base_len") val baseLen: Int = 26,
    @SerialName("span_b_len") val spanBLen: Int = 52,
    val displacement: Int = 26,
)

@Serializable
data class PsarConfigDto(
    val enabled: Boolean = false,
    val start: Double = 0.02,
    val increment: Double = 0.02,
    val maximum: Double = 0.20,
)

@Serializable
data class KeltnerConfigDto(
    val enabled: Boolean = false,
    @SerialName("ema_period") val emaPeriod: Int = 20,
    @SerialName("atr_period") val atrPeriod: Int = 10,
    val mult: Double = 2.0,
    val color: String = "#38BDF8",
)

@Serializable
data class VrvpConfigDto(
    val enabled: Boolean = true,
    @SerialName("row_count") val rowCount: Int = 240,
    @SerialName("value_area_pct") val valueAreaPct: Double = 70.0,
    @SerialName("width_pct") val widthPct: Float = 24.0f,
    @SerialName("right_side") val rightSide: Boolean = true,
    val mode: String = "up-down",
    @SerialName("volume_source") val volumeSource: String = "auto",
    @SerialName("show_poc") val showPoc: Boolean = true,
    @SerialName("show_value_area_lines") val showValueAreaLines: Boolean = false,
    @SerialName("show_labels") val showLabels: Boolean = true,
    val opacity: Float = 0.62f,
    @SerialName("up_color") val upColor: String = "#26A69A",
    @SerialName("down_color") val downColor: String = "#EF5350",
    @SerialName("poc_color") val pocColor: String = "#EF4444",
    @SerialName("va_color") val vaColor: String = "#C084FC",
    @SerialName("rows_v2") val rowsV2: Boolean = true,
    @SerialName("rows_v3") val rowsV3: Boolean = true,
)

@Serializable
data class VmcConfigDto(
    val enabled: Boolean = true,
    @SerialName("wt_channel_len") val wtChannelLen: Int = 9,
    @SerialName("wt_average_len") val wtAverageLen: Int = 12,
    @SerialName("wt_ma_len") val wtMaLen: Int = 3,
    @SerialName("ob_level1") val obLevel1: Double = 53.0,
    @SerialName("ob_level2") val obLevel2: Double = 60.0,
    @SerialName("ob_level3") val obLevel3: Double = 100.0,
    @SerialName("os_level1") val osLevel1: Double = -53.0,
    @SerialName("os_level2") val osLevel2: Double = -60.0,
    @SerialName("os_level3") val osLevel3: Double = -75.0,
    @SerialName("show_wt") val showWt: Boolean = true,
    @SerialName("show_vwap") val showVwap: Boolean = true,
    @SerialName("show_mfi") val showMfi: Boolean = true,
    @SerialName("show_mfi_bar") val showMfiBar: Boolean = true,
    @SerialName("mfi_period") val mfiPeriod: Int = 60,
    @SerialName("mfi_multiplier") val mfiMultiplier: Double = 150.0,
    @SerialName("mfi_pos_y") val mfiPosY: Double = 2.5,
    @SerialName("show_rsi") val showRsi: Boolean = true,
    @SerialName("rsi_len") val rsiLen: Int = 14,
    @SerialName("show_stoch") val showStoch: Boolean = true,
    @SerialName("stoch_rsi_len") val stochRsiLen: Int = 14,
    @SerialName("stoch_len") val stochLen: Int = 14,
    @SerialName("stoch_smooth_k") val stochSmoothK: Int = 3,
    @SerialName("stoch_smooth_d") val stochSmoothD: Int = 3,
    @SerialName("show_wt_divs") val showWtDivs: Boolean = true,
    @SerialName("show_wt_add_divs") val showWtAddDivs: Boolean = true,
    @SerialName("show_wt_hidden_divs") val showWtHiddenDivs: Boolean = false,
    @SerialName("show_rsi_divs") val showRsiDivs: Boolean = true,
    @SerialName("show_price_divs") val showPriceDivs: Boolean = false,
    @SerialName("show_gold_buy") val showGoldBuy: Boolean = true,
    @SerialName("wt_div_ob") val wtDivOb: Double = 45.0,
    @SerialName("wt_div_os") val wtDivOs: Double = -65.0,
    @SerialName("wt_div_ob_add") val wtDivObAdd: Double = 15.0,
    @SerialName("wt_div_os_add") val wtDivOsAdd: Double = -40.0,
    @SerialName("rsi_div_ob") val rsiDivOb: Double = 60.0,
    @SerialName("rsi_div_os") val rsiDivOs: Double = 30.0,
)

@Serializable
data class RsiPaneConfigDto(
    val enabled: Boolean = false,
    val period: Int = 14,
    @SerialName("ma_period") val maPeriod: Int = 14,
)

@Serializable
data class MacdConfigDto(
    val enabled: Boolean = false,
    @SerialName("fast_len") val fastLen: Int = 12,
    @SerialName("slow_len") val slowLen: Int = 26,
    @SerialName("signal_len") val signalLen: Int = 9,
)

@Serializable
data class StochRsiPaneConfigDto(
    val enabled: Boolean = false,
    @SerialName("rsi_len") val rsiLen: Int = 14,
    @SerialName("stoch_len") val stochLen: Int = 14,
    @SerialName("smooth_k") val smoothK: Int = 3,
    @SerialName("smooth_d") val smoothD: Int = 3,
)

@Serializable
data class SqueezeConfigDto(
    val enabled: Boolean = false,
    @SerialName("bb_len") val bbLen: Int = 20,
    @SerialName("bb_mult") val bbMult: Double = 2.0,
    @SerialName("kc_len") val kcLen: Int = 20,
    @SerialName("kc_mult") val kcMult: Double = 1.5,
)

@Serializable
data class AtrConfigDto(
    val enabled: Boolean = false,
    val period: Int = 14,
)

@Serializable
data class AdxConfigDto(
    val enabled: Boolean = false,
    val period: Int = 14,
    val smoothing: Int = 14,
)

@Serializable
data class CvdConfigDto(
    val enabled: Boolean = false,
)

@Serializable
data class IndicatorConfigDto(
    val emas: List<EmaConfigDto> = listOf(
        EmaConfigDto("ema-50", 50, "#EF4444", 2.0f, "close", true),
        EmaConfigDto("ema-200", 200, "#FFFFFF", 2.0f, "close", true),
    ),
    val smas: List<SmaConfigDto> = emptyList(),
    val bollinger: BollingerConfigDto = BollingerConfigDto(),
    val vwap: VwapConfigDto = VwapConfigDto(),
    val supertrend: SupertrendConfigDto = SupertrendConfigDto(),
    val ichimoku: IchimokuConfigDto = IchimokuConfigDto(),
    val psar: PsarConfigDto = PsarConfigDto(),
    val keltner: KeltnerConfigDto = KeltnerConfigDto(),
    val vrvp: VrvpConfigDto = VrvpConfigDto(),
    val vmc: VmcConfigDto = VmcConfigDto(),
    @SerialName("rsi_pane") val rsiPane: RsiPaneConfigDto = RsiPaneConfigDto(),
    val macd: MacdConfigDto = MacdConfigDto(),
    @SerialName("stoch_rsi_pane") val stochRsiPane: StochRsiPaneConfigDto = StochRsiPaneConfigDto(),
    val squeeze: SqueezeConfigDto = SqueezeConfigDto(),
    val atr: AtrConfigDto = AtrConfigDto(),
    val adx: AdxConfigDto = AdxConfigDto(),
    val cvd: CvdConfigDto = CvdConfigDto(),
    @SerialName("show_volume_bars") val showVolumeBars: Boolean = true,
    @SerialName("show_ema_axis_labels") val showEmaAxisLabels: Boolean = true,
    @SerialName("show_mark_line") val showMarkLine: Boolean = true,
    @SerialName("show_index_line") val showIndexLine: Boolean = false,
    @SerialName("show_countdown") val showCountdown: Boolean = true,
    @SerialName("grid_mode") val gridMode: String = "both",
    @SerialName("grid_opacity") val gridOpacity: Float = 0.85f,
    @SerialName("favorite_indicators") val favoriteIndicators: List<String> = listOf("vrvp", "vmc", "ema"),
) {
    fun activeCount(): Int {
        var c = 0
        if (emas.any { it.visible }) c++
        if (smas.any { it.visible }) c++
        if (vrvp.enabled) c++
        if (bollinger.enabled) c++
        if (vwap.enabled) c++
        if (supertrend.enabled) c++
        if (ichimoku.enabled) c++
        if (psar.enabled) c++
        if (keltner.enabled) c++
        if (vmc.enabled) c++
        if (rsiPane.enabled) c++
        if (macd.enabled) c++
        if (stochRsiPane.enabled) c++
        if (squeeze.enabled) c++
        if (atr.enabled) c++
        if (adx.enabled) c++
        if (cvd.enabled) c++
        return c
    }

    fun activeOscillatorCount(): Int = listOf(
        vmc.enabled,
        rsiPane.enabled,
        macd.enabled,
        stochRsiPane.enabled,
        squeeze.enabled,
        atr.enabled,
        adx.enabled,
        cvd.enabled,
    ).count { it }
}

// ==================== COMPUTED INDICATOR SERIES DTOs ====================

@Serializable
data class NamedSeriesDto(
    val id: String = "",
    val period: Int = 50,
    val color: String = "#EF4444",
    @SerialName("line_width") val lineWidth: Float = 2.0f,
    val visible: Boolean = true,
    val values: List<Double?> = emptyList(),
)

@Serializable
data class VmcBarDto(
    val time: Long,
    val wt1: Double? = null,
    val wt2: Double? = null,
    @SerialName("wt_vwap") val wtVwap: Double? = null,
    @SerialName("rsi_mfi") val rsiMfi: Double? = null,
    val rsi: Double? = null,
    @SerialName("stoch_k") val stochK: Double? = null,
    @SerialName("stoch_d") val stochD: Double? = null,
)

@Serializable
data class VmcDivDto(
    val source: String = "wt",
    val kind: String = "bull",
    val primary: Boolean = true,
    @SerialName("start_index") val startIndex: Int,
    @SerialName("end_index") val endIndex: Int,
    @SerialName("start_osc") val startOsc: Double,
    @SerialName("end_osc") val endOsc: Double,
)

@Serializable
data class VmcSignalDto(
    val index: Int,
    val wt2: Double,
    val kind: String,
)

@Serializable
data class VmcResultDto(
    val bars: List<VmcBarDto> = emptyList(),
    val divergences: List<VmcDivDto> = emptyList(),
    val signals: List<VmcSignalDto> = emptyList(),
)

@Serializable
data class BollingerDto(
    val basis: List<Double?> = emptyList(),
    val upper: List<Double?> = emptyList(),
    val lower: List<Double?> = emptyList(),
)

@Serializable
data class VwapDto(
    val vwap: List<Double?> = emptyList(),
    @SerialName("upper_1") val upper1: List<Double?> = emptyList(),
    @SerialName("lower_1") val lower1: List<Double?> = emptyList(),
    @SerialName("upper_2") val upper2: List<Double?> = emptyList(),
    @SerialName("lower_2") val lower2: List<Double?> = emptyList(),
)

@Serializable
data class SupertrendDto(
    val line: List<Double?> = emptyList(),
    val bullish: List<Boolean> = emptyList(),
    val flip: List<Boolean?> = emptyList(),
)

@Serializable
data class IchimokuDto(
    val tenkan: List<Double?> = emptyList(),
    val kijun: List<Double?> = emptyList(),
    @SerialName("span_a") val spanA: List<Double?> = emptyList(),
    @SerialName("span_b") val spanB: List<Double?> = emptyList(),
    val chikou: List<Double?> = emptyList(),
    val displacement: Int = 26,
)

@Serializable
data class PsarPointDto(
    val price: Double,
    val uptrend: Boolean,
)

@Serializable
data class KeltnerDto(
    val basis: List<Double?> = emptyList(),
    val upper: List<Double?> = emptyList(),
    val lower: List<Double?> = emptyList(),
)

@Serializable
data class RsiPaneDto(
    val rsi: List<Double?> = emptyList(),
    val ma: List<Double?> = emptyList(),
)

@Serializable
data class MacdDto(
    val macd: List<Double?> = emptyList(),
    val signal: List<Double?> = emptyList(),
    val hist: List<Double?> = emptyList(),
)

@Serializable
data class StochRsiDto(
    val k: List<Double?> = emptyList(),
    val d: List<Double?> = emptyList(),
)

@Serializable
data class SqueezeDto(
    @SerialName("val") val value: List<Double?> = emptyList(),
    @SerialName("sqz_on") val sqzOn: List<Boolean> = emptyList(),
)

@Serializable
data class AdxDto(
    val adx: List<Double?> = emptyList(),
    @SerialName("di_plus") val diPlus: List<Double?> = emptyList(),
    @SerialName("di_minus") val diMinus: List<Double?> = emptyList(),
)

@Serializable
data class CvdDto(
    val cvd: List<Double?> = emptyList(),
    @SerialName("bar_delta") val barDelta: List<Double> = emptyList(),
)

// ==================== DRAWINGS & ALERTS (1:1 WITH DESKTOP SQLITE) ====================

@Serializable
data class DrawingDto(
    val id: String,
    @SerialName("market_key") val marketKey: String,
    val color: String = "#C084FC",
    @SerialName("line_width") val lineWidth: Float = 1.8f,
    @SerialName("line_style") val lineStyle: String = "solid",
    val locked: Boolean = false,
    val visible: Boolean = true,
    val label: String? = null,
    val geometry: JsonObject,
    @SerialName("updated_at") val updatedAt: Long = 0L,
    val deleted: Boolean = false,
)

@Serializable
data class PriceAlertDto(
    val id: String,
    @SerialName("market_key") val marketKey: String,
    val timeframe: String = "15m",
    val condition: String = "cross",
    @SerialName("target_price") val targetPrice: Double = 0.0,
    val target: JsonObject? = null,
    val frequency: String = "once-per-bar",
    @SerialName("cooldown_sec") val cooldownSec: Long = 60L,
    val status: String = "active",
    val name: String = "",
    val note: String = "",
    val sound: String = "chime",
    @SerialName("desktop_notify") val desktopNotify: Boolean = true,
    @SerialName("webhook_url") val webhookUrl: String = "",
    val color: String = "#F59E0B",
    val enabled: Boolean = true,
    @SerialName("triggered_at") val triggeredAt: Long? = null,
    @SerialName("trigger_count") val triggerCount: Int = 0,
    @SerialName("last_trigger_price") val lastTriggerPrice: Double? = null,
    @SerialName("last_trigger_bar_time") val lastTriggerBarTime: Long? = null,
    @SerialName("updated_at") val updatedAt: Long = 0L,
    val deleted: Boolean = false,
) {
    fun targetKind(): String =
        (target?.get("kind") as? JsonPrimitive)?.content ?: "price"

    fun targetDrawingId(): String? =
        (target?.get("drawing_id") as? JsonPrimitive)?.content

    fun isArmed(): Boolean = !deleted && enabled && status == "active"

    fun priceTargetValue(): Double? {
        if (targetKind() != "price") return null
        val p = (target?.get("price") as? JsonPrimitive)?.content?.toDoubleOrNull() ?: targetPrice
        return if (p.isFinite() && p > 0.0) p else null
    }
}

@Serializable
data class AlertTriggerLogDto(
    val id: String,
    @SerialName("alert_id") val alertId: String,
    @SerialName("market_key") val marketKey: String,
    val timeframe: String = "15m",
    @SerialName("alert_name") val alertName: String = "",
    val message: String = "",
    @SerialName("trigger_price") val triggerPrice: Double = 0.0,
    @SerialName("reference_value") val referenceValue: Double? = null,
    @SerialName("triggered_at") val triggeredAt: Long = 0L,
    @SerialName("bar_time") val barTime: Long = 0L,
    val read: Boolean = false,
)

@Serializable
data class AlertsStateDto(
    val alerts: List<PriceAlertDto> = emptyList(),
    val logs: List<AlertTriggerLogDto> = emptyList(),
)

fun isAlertableDrawing(d: DrawingDto): Boolean {
    val kind = (d.geometry["kind"] as? JsonPrimitive)?.content ?: return false
    return kind in setOf(
        "trendline", "ray", "extended", "h-line", "h-ray",
        "channel", "fib", "rect", "long-pos", "short-pos",
    )
}

fun alertConditionLabel(cond: String): String = when (cond) {
    "crossing-up", "above" -> "Crossing Up"
    "crossing-down", "below" -> "Crossing Down"
    "greater-than" -> "Above"
    "less-than" -> "Below"
    else -> "Crossing"
}

fun alertFrequencyLabel(freq: String): String = when (freq) {
    "once" -> "Once"
    "once-per-bar-close" -> "Bar Close"
    "every-time" -> "Every Time"
    else -> "Once / Bar"
}

fun formatAlertSummary(alert: PriceAlertDto, decimals: Int): String {
    val tgt = alert.target
    val kind = alert.targetKind()
    val cond = (tgt?.get("condition") as? JsonPrimitive)?.content ?: alert.condition
    return when (kind) {
        "price" -> {
            val p = alert.priceTargetValue() ?: alert.targetPrice
            "Price ${alertConditionLabel(cond)} ${formatPrice(p, decimals)}"
        }
        "drawing" -> {
            val dk = ((tgt?.get("drawing_kind") as? JsonPrimitive)?.content ?: "line").uppercase()
            val sub = (tgt?.get("sub_target") as? JsonPrimitive)?.content ?: "line"
            val ratio = (tgt?.get("fib_ratio") as? JsonPrimitive)?.content
            val subTxt = when {
                sub == "fib-level" && ratio != null -> "Fib $ratio"
                sub == "line" -> dk
                else -> "$dk (${sub.replace('-', ' ')})"
            }
            "$subTxt ${alertConditionLabel(cond)}"
        }
        "ema-price" -> {
            val p = (tgt?.get("period") as? JsonPrimitive)?.content ?: "50"
            "Price ${alertConditionLabel(cond)} EMA $p"
        }
        "ema-cross" -> {
            val f = (tgt?.get("fast_period") as? JsonPrimitive)?.content ?: "20"
            val s = (tgt?.get("slow_period") as? JsonPrimitive)?.content ?: "50"
            "EMA $f ${alertConditionLabel(cond)} EMA $s"
        }
        "vrvp" -> {
            val lv = ((tgt?.get("level") as? JsonPrimitive)?.content ?: "poc").uppercase()
            "Price ${alertConditionLabel(cond)} VRVP $lv"
        }
        "vmc-signal" -> {
            val sg = ((tgt?.get("signal") as? JsonPrimitive)?.content ?: "big-buy")
                .replace('-', ' ')
                .replaceFirstChar { it.uppercase() }
            "VMC: $sg"
        }
        "vmc-osc" -> {
            val m = ((tgt?.get("metric") as? JsonPrimitive)?.content ?: "wt1").uppercase()
            val thr = (tgt?.get("threshold") as? JsonPrimitive)?.content ?: "0"
            "$m ${alertConditionLabel(cond)} $thr"
        }
        "vmc-stoch-cross" -> "Stoch %K ${alertConditionLabel(cond)} %D"
        "rsi-threshold" -> {
            val p = (tgt?.get("period") as? JsonPrimitive)?.content ?: "14"
            val thr = (tgt?.get("threshold") as? JsonPrimitive)?.content ?: "30"
            "RSI($p) ${alertConditionLabel(cond)} $thr"
        }
        "supertrend-flip" -> {
            when ((tgt?.get("bullish_only") as? JsonPrimitive)?.content) {
                "true" -> "Supertrend Flip Bullish"
                "false" -> "Supertrend Flip Bearish"
                else -> "Supertrend Flip (Any)"
            }
        }
        else -> "Alarm"
    }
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

// ==================== FORMATTING & TIMEFRAME MATH ====================

fun formatPrice(value: Double, decimals: Int): String {
    if (!value.isFinite()) return "—"
    val d = decimals.coerceIn(0, 8)
    val pattern = if (d == 0) "#,##0" else "#,##0." + "0".repeat(d)
    return DecimalFormat(pattern).format(value)
}

fun formatCompact(value: Double): String {
    if (!value.isFinite()) return "—"
    val a = abs(value)
    return when {
        a >= 1e9 -> String.format(Locale.US, "%.2fB", value / 1e9)
        a >= 1e6 -> String.format(Locale.US, "%.2fM", value / 1e6)
        a >= 1e3 -> String.format(Locale.US, "%.1fK", value / 1e3)
        else -> String.format(Locale.US, "%.1f", value)
    }
}

fun formatSignedDelta(value: Double, decimals: Int): String {
    if (!value.isFinite()) return "0"
    val sign = if (value >= 0.0) "+" else "-"
    return sign + formatPrice(abs(value), decimals)
}

fun formatSignedPct(pct: Double): String {
    if (!pct.isFinite()) return "0.00%"
    val sign = if (pct >= 0.0) "+" else ""
    return String.format(Locale.US, "%s%.2f%%", sign, pct)
}

fun formatClockTime(epochSec: Long): String {
    val ms = if (epochSec > 0L) epochSec * 1000L else System.currentTimeMillis()
    return SimpleDateFormat("h:mm a", Locale.getDefault()).format(Date(ms))
}

fun formatBarTimestamp(epochSec: Long): String {
    val ms = epochSec * 1000L
    return SimpleDateFormat("MMM d HH:mm", Locale.getDefault()).format(Date(ms))
}

fun formatAxisTime(epochSec: Long, stepSec: Long): String {
    val ms = epochSec * 1000L
    val fmt = when {
        stepSec >= 86400L -> "MMM d"
        stepSec >= 14400L -> "MMM d HH:mm"
        else -> "HH:mm"
    }
    return SimpleDateFormat(fmt, Locale.getDefault()).format(Date(ms))
}

val STANDARD_MINUTE_TIMEFRAMES = listOf("1m", "2m", "3m", "5m", "10m", "15m", "30m", "45m")
val STANDARD_HOUR_TIMEFRAMES = listOf("1h", "2h", "3h", "4h", "6h", "8h", "12h")
val STANDARD_DAY_TIMEFRAMES = listOf("1d", "3d", "1w", "1M")
val ALL_STANDARD_TIMEFRAMES = STANDARD_MINUTE_TIMEFRAMES + STANDARD_HOUR_TIMEFRAMES + STANDARD_DAY_TIMEFRAMES
val DEFAULT_PINNED_TIMEFRAMES = listOf("1m", "5m", "15m", "1h", "4h", "1d")

fun parseTimeframeSec(tf: String): Long? {
    val trimmed = tf.trim()
    if (trimmed.length < 2) return null
    val unit = trimmed.last()
    val num = trimmed.dropLast(1).toLongOrNull() ?: return null
    if (num <= 0L || num > 1440L) return null
    return when (unit) {
        'm' -> num * 60L
        'h' -> num * 3600L
        'd' -> num * 86400L
        'w' -> num * 604800L
        'M' -> num * 2592000L
        else -> null
    }
}

fun normalizeTimeframe(raw: String): String? {
    val trimmed = raw.trim().replace(" ", "")
    if (trimmed.length < 2) return null
    val rawUnit = trimmed.last()
    val unit = when (rawUnit) {
        'm' -> 'm'
        'M' -> 'M'
        'h', 'H' -> 'h'
        'd', 'D' -> 'd'
        'w', 'W' -> 'w'
        else -> return null
    }
    val num = trimmed.dropLast(1).toLongOrNull() ?: return null
    if (num <= 0L || num > 1440L) return null
    val canonical = "$num$unit"
    return if (parseTimeframeSec(canonical) != null) canonical else null
}

fun timeframeGroup(tf: String): String = when (tf.trim().lastOrNull()) {
    'm' -> "MINUTES"
    'h' -> "HOURS"
    else -> "DAYS"
}

fun formatIntervalLabel(tf: String): String {
    val trimmed = tf.trim()
    if (trimmed.length < 2) return trimmed
    val unit = trimmed.last()
    val num = trimmed.dropLast(1).toLongOrNull() ?: return trimmed
    val plural = num != 1L
    return when (unit) {
        'm' -> if (plural) "$num minutes" else "1 minute"
        'h' -> if (plural) "$num hours" else "1 hour"
        'd' -> if (plural) "$num days" else "1 day"
        'w' -> if (plural) "$num weeks" else "1 week"
        'M' -> if (plural) "$num months" else "1 month"
        else -> trimmed
    }
}

fun sortTimeframesChronologically(tfs: Iterable<String>): List<String> =
    tfs.mapNotNull { normalizeTimeframe(it) }
        .distinct()
        .sortedWith(compareBy<String>({ parseTimeframeSec(it) ?: Long.MAX_VALUE }, { it }))

fun remainingCandleCloseSec(nowSec: Long, tf: String): Long {
    val trimmed = tf.trim()
    if (trimmed == "1M") {
        val cal = Calendar.getInstance(TimeZone.getTimeZone("UTC")).apply {
            timeInMillis = nowSec * 1000L
            set(Calendar.DAY_OF_MONTH, 1)
            set(Calendar.HOUR_OF_DAY, 0)
            set(Calendar.MINUTE, 0)
            set(Calendar.SECOND, 0)
            set(Calendar.MILLISECOND, 0)
            add(Calendar.MONTH, 1)
        }
        return ((cal.timeInMillis / 1000L) - nowSec).coerceAtLeast(0L)
    }
    val step = parseTimeframeSec(trimmed) ?: 900L
    val open = if (trimmed.endsWith('w')) {
        val monOffset = 4L * 86400L
        val shifted = nowSec - monOffset
        Math.floorDiv(shifted, step) * step + monOffset
    } else {
        Math.floorDiv(nowSec, step) * step
    }
    return ((open + step) - nowSec).coerceAtLeast(0L)
}

fun formatCountdown(remSec: Long): String {
    val s = remSec.coerceAtLeast(0L)
    val days = s / 86400L
    val hours = (s % 86400L) / 3600L
    val mins = (s % 3600L) / 60L
    val secs = s % 60L
    return when {
        days > 0L -> String.format(Locale.US, "%dd %02dh", days, hours)
        hours > 0L -> String.format(Locale.US, "%02d:%02d:%02d", hours, mins, secs)
        else -> String.format(Locale.US, "%02d:%02d", mins, secs)
    }
}

fun parseHexColor(hex: String, fallback: Long = 0xFFC084FC): Long {
    val clean = hex.trim().removePrefix("#")
    return try {
        when (clean.length) {
            6 -> 0xFF000000L or clean.toLong(16)
            8 -> clean.toLong(16)
            else -> fallback
        }
    } catch (_: Throwable) {
        fallback
    }
}
