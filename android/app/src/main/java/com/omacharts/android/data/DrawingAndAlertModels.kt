package com.omacharts.android.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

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

private val ALERTABLE_DRAWING_KINDS = setOf(
    "trendline", "ray", "extended", "h-line", "h-ray",
    "channel", "fib", "rect", "long-pos", "short-pos",
)

fun isAlertableDrawing(d: DrawingDto): Boolean {
    val kind = (d.geometry["kind"] as? JsonPrimitive)?.content ?: return false
    return kind in ALERTABLE_DRAWING_KINDS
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

/** Sensible per-market decimal precision when rendering global alarm lists without an active chart bundle. */
fun defaultDecimalsForMarket(marketKey: String): Int {
    val sym = marketKey.substringAfter(":").uppercase()
    val base = sym.substringBefore("-")
    return when {
        base == "NIGHT" -> 6
        base == "ADA" || base == "DOGE" || sym.endsWith("=X") -> 5
        base == "XRP" || base == "SUI" -> 4
        base == "HYPE" || base == "XAG" -> 3
        base == "BTC" -> 1
        else -> 2
    }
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
