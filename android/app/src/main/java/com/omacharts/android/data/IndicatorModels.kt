package com.omacharts.android.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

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
    @SerialName("rows_layout") val rowsLayout: String = "number-of-rows",
    @SerialName("row_count") val rowCount: Int = 24,
    @SerialName("ticks_per_row") val ticksPerRow: Int = 10,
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
    @SerialName("rows_v4") val rowsV4: Boolean = true,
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
    fun activeOscillatorCount(): Int {
        var count = 0
        if (vmc.enabled) count++
        if (rsiPane.enabled) count++
        if (macd.enabled) count++
        if (stochRsiPane.enabled) count++
        if (squeeze.enabled) count++
        if (atr.enabled) count++
        if (adx.enabled) count++
        if (cvd.enabled) count++
        return count
    }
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
