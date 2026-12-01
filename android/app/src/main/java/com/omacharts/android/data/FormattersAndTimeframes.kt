package com.omacharts.android.data

import java.text.DecimalFormat
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale
import java.util.TimeZone
import kotlin.math.abs

// ==================== THREAD-LOCAL CACHED FORMATTERS (ZERO PER-FRAME ALLOCATION) ====================

private val PRICE_FORMATTERS: ThreadLocal<Array<DecimalFormat>> = ThreadLocal.withInitial {
    Array(9) { d ->
        val pattern = if (d == 0) "#,##0" else "#,##0." + "0".repeat(d)
        DecimalFormat(pattern)
    }
}

private val CLOCK_FMT: ThreadLocal<SimpleDateFormat> = ThreadLocal.withInitial {
    SimpleDateFormat("h:mm a", Locale.getDefault())
}

private val BAR_TS_FMT: ThreadLocal<SimpleDateFormat> = ThreadLocal.withInitial {
    SimpleDateFormat("MMM d HH:mm", Locale.getDefault())
}

private val AXIS_DAY_FMT: ThreadLocal<SimpleDateFormat> = ThreadLocal.withInitial {
    SimpleDateFormat("MMM d", Locale.getDefault())
}

private val AXIS_TIME_FMT: ThreadLocal<SimpleDateFormat> = ThreadLocal.withInitial {
    SimpleDateFormat("HH:mm", Locale.getDefault())
}

private val UTC_CALENDAR: ThreadLocal<Calendar> = ThreadLocal.withInitial {
    Calendar.getInstance(TimeZone.getTimeZone("UTC"))
}

fun formatPrice(value: Double, decimals: Int): String {
    if (!value.isFinite()) return "—"
    val d = decimals.coerceIn(0, 8)
    return PRICE_FORMATTERS.get()!![d].format(value)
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
    return CLOCK_FMT.get()!!.format(Date(ms))
}

fun formatBarTimestamp(epochSec: Long): String {
    return BAR_TS_FMT.get()!!.format(Date(epochSec * 1000L))
}

fun formatAxisTime(epochSec: Long, stepSec: Long): String {
    val date = Date(epochSec * 1000L)
    return when {
        stepSec >= 86400L -> AXIS_DAY_FMT.get()!!.format(date)
        stepSec >= 14400L -> BAR_TS_FMT.get()!!.format(date)
        else -> AXIS_TIME_FMT.get()!!.format(date)
    }
}

// ==================== TIMEFRAME CONSTANTS & MATH ====================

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
        val cal = UTC_CALENDAR.get()!!
        cal.timeInMillis = nowSec * 1000L
        cal.set(Calendar.DAY_OF_MONTH, 1)
        cal.set(Calendar.HOUR_OF_DAY, 0)
        cal.set(Calendar.MINUTE, 0)
        cal.set(Calendar.SECOND, 0)
        cal.set(Calendar.MILLISECOND, 0)
        cal.add(Calendar.MONTH, 1)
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
