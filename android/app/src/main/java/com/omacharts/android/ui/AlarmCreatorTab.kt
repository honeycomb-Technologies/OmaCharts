package com.omacharts.android.ui

import android.Manifest
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.DrawingDto
import com.omacharts.android.data.IndicatorConfigDto
import com.omacharts.android.data.PriceAlertDto
import com.omacharts.android.data.formatPrice
import com.omacharts.android.data.isAlertableDrawing
import com.omacharts.android.data.parseHexColor
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.math.abs

private fun subTargetsForKind(kind: String): List<Pair<String, String>> = when (kind) {
    "channel", "rect" -> listOf("upper" to "Upper", "lower" to "Lower", "midline" to "Midline")
    "long-pos", "short-pos" -> listOf("target" to "Target", "stop" to "Stop", "entry" to "Entry")
    "fib" -> listOf("fib-level" to "Fib Ratio")
    else -> listOf("line" to "Line")
}

@Composable
internal fun ColumnScope.AlarmCreatorTab(
    marketKey: String,
    timeframe: String,
    currentPrice: Double,
    decimals: Int,
    drawings: List<DrawingDto>,
    indicators: IndicatorConfigDto,
    seed: AlarmSheetSeed,
    palette: OmaPalette,
    onCreateAlert: (PriceAlertDto) -> Unit,
) {
    val context = LocalContext.current
    val notifLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) {}

    val alertableDrawings = remember(drawings) { drawings.filter { !it.deleted && isAlertableDrawing(it) } }
    var targetTab by remember(seed) { mutableStateOf(seed.targetTab) }

    // Key strictly on (seed, marketKey) so 4-second live price ticks NEVER wipe what the user typed!
    var priceText by remember(seed, marketKey) {
        mutableStateOf(if (currentPrice > 0.0) formatPrice(currentPrice, decimals).replace(",", "") else "")
    }
    var userEditedPrice by remember(seed, marketKey) { mutableStateOf(false) }
    LaunchedEffect(currentPrice) {
        if (!userEditedPrice && priceText.isBlank() && currentPrice > 0.0) {
            priceText = formatPrice(currentPrice, decimals).replace(",", "")
        }
    }

    var condition by remember(seed) {
        mutableStateOf(if (seed.targetTab == MobileAlarmTargetTab.INDICATOR) "crossing-up" else "crossing")
    }
    var selectedDrawingId by remember(seed, alertableDrawings) {
        mutableStateOf(seed.drawingId ?: alertableDrawings.firstOrNull()?.id)
    }
    val selectedDrawing = alertableDrawings.firstOrNull { it.id == selectedDrawingId }
    val selectedDrawingKind = (selectedDrawing?.geometry?.get("kind") as? JsonPrimitive)?.content ?: "trendline"
    var drawingSubTarget by remember(selectedDrawingId, selectedDrawingKind) {
        mutableStateOf(subTargetsForKind(selectedDrawingKind).first().first)
    }
    var fibRatio by remember { mutableDoubleStateOf(0.618) }

    var indicatorKind by remember(seed) { mutableStateOf(seed.indicatorKind) }
    var emaPeriod by remember(indicators) { mutableIntStateOf(indicators.emas.firstOrNull { it.visible }?.period ?: 50) }
    var emaFast by remember { mutableIntStateOf(20) }
    var emaSlow by remember { mutableIntStateOf(50) }
    var vrvpLevel by remember { mutableStateOf("poc") }
    var vmcSignal by remember { mutableStateOf("big-buy") }
    var vmcMetric by remember { mutableStateOf("wt1") }
    var oscThreshold by remember(seed) {
        mutableStateOf(if (seed.indicatorKind == MobileAlarmIndicatorKind.RSI) "30" else "0")
    }
    var supertrendDir by remember { mutableStateOf("any") }

    var frequency by remember { mutableStateOf("once-per-bar") }
    var sound by remember { mutableStateOf("chime") }
    var nameText by remember(seed, selectedDrawing) {
        mutableStateOf(
            if (seed.targetTab == MobileAlarmTargetTab.DRAWING && selectedDrawing != null) {
                selectedDrawing.label?.takeIf { it.isNotBlank() } ?: "${selectedDrawingKind.uppercase()} Alarm"
            } else {
                ""
            },
        )
    }
    var noteText by remember { mutableStateOf("") }
    var webhookText by remember { mutableStateOf("") }
    var submitError by remember(seed, targetTab) { mutableStateOf<String?>(null) }

    val fieldColors = OutlinedTextFieldDefaults.colors(
        focusedBorderColor = palette.accent,
        unfocusedBorderColor = palette.border,
        focusedTextColor = palette.text,
        unfocusedTextColor = palette.text,
        focusedContainerColor = palette.bg,
        unfocusedContainerColor = palette.bg,
    )

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .weight(1f, fill = false)
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            MobileAlarmTargetTab.entries.forEach { tab ->
                SmallPillChip(tab.label, targetTab == tab, palette) { targetTab = tab }
            }
        }

        var needsCondition = true
        when (targetTab) {
            MobileAlarmTargetTab.PRICE -> {
                OutlinedTextField(
                    value = priceText,
                    onValueChange = {
                        userEditedPrice = true
                        priceText = it
                        submitError = null
                    },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                    label = { Text("Target Price", color = palette.textMuted, fontSize = 11.5.sp) },
                    modifier = Modifier.fillMaxWidth(),
                    colors = fieldColors,
                )
                val parsedTarget = priceText.trim().replace(",", "").toDoubleOrNull()
                if (parsedTarget != null && parsedTarget.isFinite() && parsedTarget > 0.0 && currentPrice > 0.0) {
                    val deltaPct = ((parsedTarget - currentPrice) / currentPrice) * 100.0
                    val dirLabel = when {
                        deltaPct > 0.005 -> "+%.2f%% above current".format(deltaPct)
                        deltaPct < -0.005 -> "%.2f%% below current".format(deltaPct)
                        else -> "At current price"
                    }
                    val dirColor = when {
                        deltaPct > 0.005 -> palette.up
                        deltaPct < -0.005 -> palette.down
                        else -> palette.textMuted
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = dirLabel,
                            color = dirColor,
                            style = TNUM_STYLE,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                        )
                        Text(
                            text = "Last ${formatPrice(currentPrice, decimals)}",
                            color = palette.textMuted,
                            style = TNUM_STYLE,
                            fontSize = 12.sp,
                        )
                    }
                }
            }
            MobileAlarmTargetTab.DRAWING -> {
                if (alertableDrawings.isEmpty()) {
                    Text(
                        text = "Draw a Trendline, Horizontal Line, Ray, Channel, Fib, Rectangle, or Position box first — then tap the bell icon on its toolbar.",
                        color = palette.textMuted,
                        fontSize = 12.sp,
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(8.dp))
                            .background(palette.bg)
                            .padding(12.dp),
                    )
                } else {
                    Text("SELECT LINE / DRAWING", color = palette.textMuted, fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
                    alertableDrawings.forEach { drw ->
                        val isSel = drw.id == selectedDrawingId
                        val k = (drw.geometry["kind"] as? JsonPrimitive)?.content ?: "line"
                        val title = drw.label?.takeIf { it.isNotBlank() } ?: k.uppercase()
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(7.dp))
                                .background(if (isSel) palette.accentSoft else palette.bg)
                                .border(
                                    width = if (isSel) 1.dp else 0.5.dp,
                                    color = if (isSel) palette.accent else palette.border,
                                    shape = RoundedCornerShape(7.dp),
                                )
                                .clickable { selectedDrawingId = drw.id }
                                .padding(horizontal = 10.dp, vertical = 9.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(10.dp)
                                    .clip(CircleShape)
                                    .background(Color(parseHexColor(drw.color))),
                            )
                            Text(
                                text = title,
                                color = if (isSel) palette.accent else palette.text,
                                fontSize = 12.5.sp,
                                fontWeight = if (isSel) FontWeight.SemiBold else FontWeight.Normal,
                                modifier = Modifier.weight(1f),
                            )
                            Text(
                                text = k.uppercase(),
                                color = palette.textMuted,
                                fontFamily = FontFamily.Monospace,
                                fontSize = 10.sp,
                            )
                        }
                    }

                    val subs = subTargetsForKind(selectedDrawingKind)
                    if (subs.size > 1) {
                        Text("BOUNDARY", color = palette.textMuted, fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            subs.forEach { (slug, lbl) ->
                                SmallPillChip(lbl, drawingSubTarget == slug, palette) { drawingSubTarget = slug }
                            }
                        }
                    }
                    if (selectedDrawingKind == "fib") {
                        Text("FIB RATIO", color = palette.textMuted, fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
                        Row(
                            modifier = Modifier.horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            listOf(0.236, 0.382, 0.5, 0.618, 0.65, 0.786, 1.0, 1.618).forEach { r ->
                                SmallPillChip("$r", abs(fibRatio - r) < 0.001, palette) {
                                    drawingSubTarget = "fib-level"
                                    fibRatio = r
                                }
                            }
                        }
                    }
                }
            }
            MobileAlarmTargetTab.INDICATOR -> {
                Text("INDICATOR", color = palette.textMuted, fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    MobileAlarmIndicatorKind.entries.forEach { k ->
                        SmallPillChip(k.label, indicatorKind == k, palette) { indicatorKind = k }
                    }
                }

                when (indicatorKind) {
                    MobileAlarmIndicatorKind.EMA_PRICE -> {
                        Text("EMA PERIOD", color = palette.textMuted, fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
                        Row(
                            modifier = Modifier.horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(5.dp),
                        ) {
                            listOf(9, 20, 21, 50, 100, 200).forEach { p ->
                                SmallPillChip("EMA $p", emaPeriod == p, palette) { emaPeriod = p }
                            }
                        }
                    }
                    MobileAlarmIndicatorKind.EMA_CROSS -> {
                        Text("EMA PAIR", color = palette.textMuted, fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
                        Row(horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                            listOf(9 to 21, 20 to 50, 50 to 200, 12 to 26).forEach { (f, s) ->
                                SmallPillChip("$f × $s", emaFast == f && emaSlow == s, palette) {
                                    emaFast = f
                                    emaSlow = s
                                }
                            }
                        }
                    }
                    MobileAlarmIndicatorKind.VRVP -> {
                        Text("VOLUME PROFILE LEVEL", color = palette.textMuted, fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            listOf("poc" to "POC", "vah" to "VAH", "val" to "VAL").forEach { (k, lbl) ->
                                SmallPillChip(lbl, vrvpLevel == k, palette) { vrvpLevel = k }
                            }
                        }
                    }
                    MobileAlarmIndicatorKind.VMC_SIGNAL -> {
                        needsCondition = false
                        Text("VMC CIPHER B SIGNAL", color = palette.textMuted, fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
                        Row(
                            modifier = Modifier.horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(5.dp),
                        ) {
                            listOf(
                                "big-buy" to "Big Buy Dot",
                                "big-sell" to "Big Sell Dot",
                                "wt-bull-cross" to "WT Bull Cross",
                                "wt-bear-cross" to "WT Bear Cross",
                                "gold-buy" to "Gold Buy",
                                "wt-bull-div" to "WT Bull Div",
                                "wt-bear-div" to "WT Bear Div",
                                "rsi-bull-div" to "RSI Bull Div",
                            ).forEach { (k, lbl) ->
                                SmallPillChip(lbl, vmcSignal == k, palette) { vmcSignal = k }
                            }
                        }
                    }
                    MobileAlarmIndicatorKind.VMC_OSC -> {
                        Row(
                            modifier = Modifier.horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(5.dp),
                        ) {
                            listOf(
                                "wt1" to "WT1",
                                "wt2" to "WT2",
                                "rsi-mfi" to "MFI",
                                "rsi" to "RSI",
                                "stoch-k" to "Stoch K",
                            ).forEach { (k, lbl) ->
                                SmallPillChip(lbl, vmcMetric == k, palette) { vmcMetric = k }
                            }
                        }
                        OutlinedTextField(
                            value = oscThreshold,
                            onValueChange = { oscThreshold = it },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                            label = { Text("Threshold", color = palette.textMuted, fontSize = 11.5.sp) },
                            modifier = Modifier.fillMaxWidth(),
                            colors = fieldColors,
                        )
                    }
                    MobileAlarmIndicatorKind.VMC_STOCH -> {}
                    MobileAlarmIndicatorKind.RSI -> {
                        Row(horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                            listOf("30", "50", "70", "80").forEach { v ->
                                SmallPillChip(v, oscThreshold.trim() == v, palette) { oscThreshold = v }
                            }
                        }
                        OutlinedTextField(
                            value = oscThreshold,
                            onValueChange = { oscThreshold = it },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                            label = { Text("RSI(${indicators.rsiPane.period}) Threshold", color = palette.textMuted, fontSize = 11.5.sp) },
                            modifier = Modifier.fillMaxWidth(),
                            colors = fieldColors,
                        )
                    }
                    MobileAlarmIndicatorKind.SUPERTREND -> {
                        needsCondition = false
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            listOf("any" to "Any Flip", "bull" to "Bullish", "bear" to "Bearish").forEach { (k, lbl) ->
                                SmallPillChip(lbl, supertrendDir == k, palette) { supertrendDir = k }
                            }
                        }
                    }
                }
            }
        }

        if (needsCondition) {
            Text("CONDITION", color = palette.textMuted, fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
            Row(
                modifier = Modifier.horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(5.dp),
            ) {
                listOf(
                    "crossing" to "Crossing",
                    "crossing-up" to "Cross Up",
                    "crossing-down" to "Cross Down",
                    "greater-than" to "Above",
                    "less-than" to "Below",
                ).forEach { (k, lbl) ->
                    SmallPillChip(lbl, condition == k, palette) { condition = k }
                }
            }
        }

        Text("FREQUENCY", color = palette.textMuted, fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            listOf(
                "once" to "Once",
                "once-per-bar" to "Once / Bar",
                "once-per-bar-close" to "Bar Close",
                "every-time" to "Every Time",
            ).forEach { (k, lbl) ->
                SmallPillChip(lbl, frequency == k, palette) { frequency = k }
            }
        }

        Text("SOUND", color = palette.textMuted, fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            listOf(
                "chime" to "Chime",
                "bell" to "Bell",
                "ping" to "Ping",
                "urgent" to "Urgent",
                "none" to "Mute",
            ).forEach { (k, lbl) ->
                SmallPillChip(lbl, sound == k, palette) { sound = k }
            }
        }

        OutlinedTextField(
            value = nameText,
            onValueChange = { nameText = it },
            singleLine = true,
            label = { Text("Alarm Name (optional)", color = palette.textMuted, fontSize = 11.5.sp) },
            modifier = Modifier.fillMaxWidth(),
            colors = fieldColors,
        )
        OutlinedTextField(
            value = noteText,
            onValueChange = { noteText = it },
            singleLine = true,
            label = { Text("Custom Message (optional)", color = palette.textMuted, fontSize = 11.5.sp) },
            modifier = Modifier.fillMaxWidth(),
            colors = fieldColors,
        )
        OutlinedTextField(
            value = webhookText,
            onValueChange = { webhookText = it },
            singleLine = true,
            label = { Text("Webhook URL — Discord / Slack (optional)", color = palette.textMuted, fontSize = 11.5.sp) },
            modifier = Modifier.fillMaxWidth(),
            colors = fieldColors,
        )
    }

    if (submitError != null) {
        Text(
            text = submitError!!,
            color = palette.down,
            fontSize = 12.5.sp,
            fontWeight = FontWeight.Medium,
        )
    }

    Button(
        onClick = {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                !AlertNotificationHelper.hasNotificationPermission(context)
            ) {
                notifLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
            }
            var legacyPrice = currentPrice
            val targetObj = when (targetTab) {
                MobileAlarmTargetTab.PRICE -> {
                    val p = priceText.trim().replace(",", "").toDoubleOrNull()
                    if (p == null || !p.isFinite() || p <= 0.0) {
                        submitError = "Enter a valid positive target price"
                        return@Button
                    }
                    submitError = null
                    legacyPrice = p
                    buildJsonObject {
                        put("kind", "price")
                        put("price", p)
                        put("condition", condition)
                    }
                }
                MobileAlarmTargetTab.DRAWING -> {
                    val drw = selectedDrawing
                    if (drw == null) {
                        submitError = "Draw and select a line or shape on the chart first"
                        return@Button
                    }
                    submitError = null
                    buildJsonObject {
                        put("kind", "drawing")
                        put("drawing_id", drw.id)
                        put("drawing_kind", selectedDrawingKind)
                        put("sub_target", drawingSubTarget)
                        if (drawingSubTarget == "fib-level") put("fib_ratio", fibRatio)
                        put("condition", condition)
                    }
                }
                MobileAlarmTargetTab.INDICATOR -> when (indicatorKind) {
                    MobileAlarmIndicatorKind.EMA_PRICE -> buildJsonObject {
                        put("kind", "ema-price")
                        put("ema_id", "ema-$emaPeriod")
                        put("period", emaPeriod)
                        put("source", "close")
                        put("condition", condition)
                    }
                    MobileAlarmIndicatorKind.EMA_CROSS -> buildJsonObject {
                        put("kind", "ema-cross")
                        put("fast_ema_id", "ema-$emaFast")
                        put("fast_period", emaFast)
                        put("slow_ema_id", "ema-$emaSlow")
                        put("slow_period", emaSlow)
                        put("condition", condition)
                    }
                    MobileAlarmIndicatorKind.VRVP -> buildJsonObject {
                        put("kind", "vrvp")
                        put("level", vrvpLevel)
                        put("condition", condition)
                    }
                    MobileAlarmIndicatorKind.VMC_SIGNAL -> buildJsonObject {
                        put("kind", "vmc-signal")
                        put("signal", vmcSignal)
                    }
                    MobileAlarmIndicatorKind.VMC_OSC -> buildJsonObject {
                        put("kind", "vmc-osc")
                        put("metric", vmcMetric)
                        put("condition", condition)
                        put("threshold", oscThreshold.trim().toDoubleOrNull() ?: 0.0)
                    }
                    MobileAlarmIndicatorKind.VMC_STOCH -> buildJsonObject {
                        put("kind", "vmc-stoch-cross")
                        put("condition", condition)
                    }
                    MobileAlarmIndicatorKind.RSI -> buildJsonObject {
                        put("kind", "rsi-threshold")
                        put("period", indicators.rsiPane.period)
                        put("condition", condition)
                        put("threshold", (oscThreshold.trim().toDoubleOrNull() ?: 30.0).coerceIn(1.0, 99.0))
                    }
                    MobileAlarmIndicatorKind.SUPERTREND -> buildJsonObject {
                        put("kind", "supertrend-flip")
                        if (supertrendDir == "bull") put("bullish_only", true)
                        else if (supertrendDir == "bear") put("bullish_only", false)
                    }
                }
            }
            val now = System.currentTimeMillis() / 1000L
            val alert = PriceAlertDto(
                id = "mob-al-$now-${System.nanoTime() and 0xFFFF}",
                marketKey = marketKey,
                timeframe = timeframe,
                condition = when (condition) {
                    "crossing-up", "greater-than" -> "above"
                    "crossing-down", "less-than" -> "below"
                    else -> "cross"
                },
                targetPrice = legacyPrice,
                target = targetObj,
                frequency = frequency,
                status = "active",
                name = nameText.trim(),
                note = noteText.trim(),
                sound = sound,
                desktopNotify = true,
                webhookUrl = webhookText.trim(),
                enabled = true,
                updatedAt = now,
            )
            onCreateAlert(alert)
        },
        modifier = Modifier.fillMaxWidth().height(46.dp),
        shape = RoundedCornerShape(10.dp),
        colors = ButtonDefaults.buttonColors(containerColor = palette.accent),
    ) {
        Text(
            text = "Create Alarm",
            color = palette.onAccent,
            fontWeight = FontWeight.SemiBold,
            fontSize = 14.sp,
        )
    }
}
