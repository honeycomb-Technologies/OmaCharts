package com.omacharts.android.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.material.icons.outlined.KeyboardArrowUp
import androidx.compose.material.icons.outlined.StarOutline
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.ALL_STANDARD_TIMEFRAMES
import com.omacharts.android.data.STANDARD_DAY_TIMEFRAMES
import com.omacharts.android.data.STANDARD_HOUR_TIMEFRAMES
import com.omacharts.android.data.STANDARD_MINUTE_TIMEFRAMES
import com.omacharts.android.data.formatIntervalLabel
import com.omacharts.android.data.normalizeTimeframe
import com.omacharts.android.data.sortTimeframesChronologically
import com.omacharts.android.data.timeframeGroup

private val CUSTOM_UNITS = listOf(
    'm' to "Min",
    'h' to "Hour",
    'd' to "Day",
    'w' to "Week",
    'M' to "Month",
)

@Composable
fun TimeframePickerSheet(
    activeTimeframe: String,
    pinnedTimeframes: List<String>,
    customTimeframes: List<String>,
    palette: OmaPalette,
    onSelectTimeframe: (String) -> Unit,
    onTogglePin: (String) -> Unit,
    onAddCustom: (String) -> Unit,
    onDeleteCustom: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    var showAddRow by remember { mutableStateOf(false) }
    var customNumber by remember { mutableStateOf("") }
    var customUnit by remember { mutableStateOf('m') }
    var addError by remember { mutableStateOf<String?>(null) }

    var minutesExpanded by remember { mutableStateOf(true) }
    var hoursExpanded by remember { mutableStateOf(true) }
    var daysExpanded by remember { mutableStateOf(true) }

    val pinnedSet = remember(pinnedTimeframes) { pinnedTimeframes.toSet() }
    val standardSet = remember { ALL_STANDARD_TIMEFRAMES.toSet() }

    val minuteItems = remember(customTimeframes) {
        sortTimeframesChronologically(
            STANDARD_MINUTE_TIMEFRAMES + customTimeframes.filter { timeframeGroup(it) == "MINUTES" },
        )
    }
    val hourItems = remember(customTimeframes) {
        sortTimeframesChronologically(
            STANDARD_HOUR_TIMEFRAMES + customTimeframes.filter { timeframeGroup(it) == "HOURS" },
        )
    }
    val dayItems = remember(customTimeframes) {
        sortTimeframesChronologically(
            STANDARD_DAY_TIMEFRAMES + customTimeframes.filter { timeframeGroup(it) == "DAYS" },
        )
    }

    fun submitCustom() {
        val raw = customNumber.trim()
        if (raw.isEmpty()) {
            addError = "Enter a number (e.g. 7 or 7m)"
            return
        }
        val candidate = if (raw.last().isLetter()) raw else "$raw$customUnit"
        val normalized = normalizeTimeframe(candidate)
        if (normalized == null) {
            addError = "Use 1–1440 with m, h, d, w, or M"
            return
        }
        addError = null
        customNumber = ""
        showAddRow = false
        onAddCustom(normalized)
    }

    BackHandler(onBack = onDismiss)

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.58f))
            .clickable(onClick = onDismiss),
    ) {
        Column(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .widthIn(max = 560.dp)
                .heightIn(max = 600.dp)
                .clip(RoundedCornerShape(topStart = 18.dp, topEnd = 18.dp))
                .background(palette.surface)
                .border(0.75.dp, palette.border, RoundedCornerShape(topStart = 18.dp, topEnd = 18.dp))
                .pointerInput(Unit) {}
                .navigationBarsPadding()
                .imePadding()
                .padding(top = 8.dp, bottom = 8.dp),
        ) {
            Box(
                modifier = Modifier
                    .align(Alignment.CenterHorizontally)
                    .padding(bottom = 4.dp)
                    .size(width = 36.dp, height = 4.dp)
                    .clip(CircleShape)
                    .background(palette.border),
            )
            // Top bar: "+ Add custom interval..." matching TradingView's interval picker
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable {
                        showAddRow = !showAddRow
                        addError = null
                    }
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Icon(
                    imageVector = Icons.Outlined.Add,
                    contentDescription = "Add custom interval",
                    tint = if (showAddRow) palette.accent else palette.text,
                    modifier = Modifier.size(23.dp),
                )
                Text(
                    text = "Add custom interval...",
                    color = if (showAddRow) palette.accent else palette.text,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Medium,
                    modifier = Modifier.weight(1f),
                )
                Box(
                    modifier = Modifier
                        .size(38.dp)
                        .clip(RoundedCornerShape(7.dp))
                        .clickable(onClick = onDismiss),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Outlined.Close,
                        contentDescription = "Close",
                        tint = palette.textMuted,
                        modifier = Modifier.size(24.dp),
                    )
                }
            }

            if (showAddRow) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(palette.surfaceAlt.copy(alpha = 0.65f))
                        .padding(horizontal = 16.dp, vertical = 10.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        OutlinedTextField(
                            value = customNumber,
                            onValueChange = {
                                customNumber = it
                                addError = null
                            },
                            singleLine = true,
                            placeholder = {
                                Text("e.g. 7, 20, 45", color = palette.textMuted, fontSize = 12.5.sp)
                            },
                            keyboardOptions = KeyboardOptions(
                                keyboardType = KeyboardType.Text,
                                imeAction = ImeAction.Done,
                            ),
                            keyboardActions = KeyboardActions(onDone = { submitCustom() }),
                            colors = OutlinedTextFieldDefaults.colors(
                                focusedBorderColor = palette.accent,
                                unfocusedBorderColor = palette.border,
                                focusedTextColor = palette.text,
                                unfocusedTextColor = palette.text,
                                focusedContainerColor = palette.bg,
                                unfocusedContainerColor = palette.bg,
                            ),
                            shape = RoundedCornerShape(8.dp),
                            modifier = Modifier.weight(1f),
                        )
                        Box(
                            modifier = Modifier
                                .height(48.dp)
                                .clip(RoundedCornerShape(8.dp))
                                .background(palette.accent)
                                .clickable { submitCustom() }
                                .padding(horizontal = 16.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = "Add",
                                color = palette.onAccent,
                                fontSize = 13.5.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                    }

                    // Unit selector strip
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        CUSTOM_UNITS.forEach { (unitChar, label) ->
                            val selected = customUnit == unitChar
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(6.dp))
                                    .background(if (selected) palette.accentSoft else palette.bg)
                                    .border(
                                        width = 0.8.dp,
                                        color = if (selected) palette.accent else palette.border,
                                        shape = RoundedCornerShape(6.dp),
                                    )
                                    .clickable { customUnit = unitChar }
                                    .padding(horizontal = 10.dp, vertical = 6.dp),
                            ) {
                                Text(
                                    text = label,
                                    color = if (selected) palette.accent else palette.textMuted,
                                    fontSize = 13.5.sp,
                                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                                )
                            }
                        }
                    }

                    if (addError != null) {
                        Text(
                            text = addError!!,
                            color = palette.down,
                            fontSize = 11.5.sp,
                        )
                    }
                }
            }

            HorizontalDivider(color = palette.border, thickness = 0.6.dp)

            // Grouped chronological interval sections
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(vertical = 4.dp),
            ) {
                IntervalSectionHeader(
                    title = "MINUTES",
                    expanded = minutesExpanded,
                    palette = palette,
                    onToggle = { minutesExpanded = !minutesExpanded },
                )
                if (minutesExpanded) {
                    minuteItems.forEach { tf ->
                        IntervalRow(
                            tf = tf,
                            active = tf == activeTimeframe,
                            starred = tf in pinnedSet,
                            isCustom = tf !in standardSet,
                            palette = palette,
                            onSelect = {
                                onSelectTimeframe(tf)
                                onDismiss()
                            },
                            onToggleStar = { onTogglePin(tf) },
                            onDelete = { onDeleteCustom(tf) },
                        )
                    }
                }

                HorizontalDivider(
                    color = palette.border.copy(alpha = 0.6f),
                    thickness = 0.5.dp,
                    modifier = Modifier.padding(vertical = 4.dp),
                )

                IntervalSectionHeader(
                    title = "HOURS",
                    expanded = hoursExpanded,
                    palette = palette,
                    onToggle = { hoursExpanded = !hoursExpanded },
                )
                if (hoursExpanded) {
                    hourItems.forEach { tf ->
                        IntervalRow(
                            tf = tf,
                            active = tf == activeTimeframe,
                            starred = tf in pinnedSet,
                            isCustom = tf !in standardSet,
                            palette = palette,
                            onSelect = {
                                onSelectTimeframe(tf)
                                onDismiss()
                            },
                            onToggleStar = { onTogglePin(tf) },
                            onDelete = { onDeleteCustom(tf) },
                        )
                    }
                }

                HorizontalDivider(
                    color = palette.border.copy(alpha = 0.6f),
                    thickness = 0.5.dp,
                    modifier = Modifier.padding(vertical = 4.dp),
                )

                IntervalSectionHeader(
                    title = "DAYS",
                    expanded = daysExpanded,
                    palette = palette,
                    onToggle = { daysExpanded = !daysExpanded },
                )
                if (daysExpanded) {
                    dayItems.forEach { tf ->
                        IntervalRow(
                            tf = tf,
                            active = tf == activeTimeframe,
                            starred = tf in pinnedSet,
                            isCustom = tf !in standardSet,
                            palette = palette,
                            onSelect = {
                                onSelectTimeframe(tf)
                                onDismiss()
                            },
                            onToggleStar = { onTogglePin(tf) },
                            onDelete = { onDeleteCustom(tf) },
                        )
                    }
                }

                Spacer(Modifier.height(10.dp))
            }
        }
    }
}

@Composable
private fun IntervalSectionHeader(
    title: String,
    expanded: Boolean,
    palette: OmaPalette,
    onToggle: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onToggle)
            .padding(horizontal = 16.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = title,
            color = palette.textMuted,
            fontSize = 12.5.sp,
            fontWeight = FontWeight.SemiBold,
            letterSpacing = 0.8.sp,
            modifier = Modifier.weight(1f),
        )
        Icon(
            imageVector = if (expanded) Icons.Outlined.KeyboardArrowUp else Icons.Outlined.KeyboardArrowDown,
            contentDescription = if (expanded) "Collapse $title" else "Expand $title",
            tint = palette.textMuted,
            modifier = Modifier.size(21.dp),
        )
    }
}

@Composable
private fun IntervalRow(
    tf: String,
    active: Boolean,
    starred: Boolean,
    isCustom: Boolean,
    palette: OmaPalette,
    onSelect: () -> Unit,
    onToggleStar: () -> Unit,
    onDelete: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 8.dp, vertical = 1.dp)
            .clip(RoundedCornerShape(8.dp))
            .background(if (active) palette.accentSoft else Color.Transparent)
            .clickable(onClick = onSelect)
            .padding(start = 12.dp, end = 6.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = formatIntervalLabel(tf),
            color = if (active) palette.accent else palette.text,
            fontSize = 16.sp,
            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
            modifier = Modifier.weight(1f),
        )
        if (isCustom) {
            Text(
                text = "custom",
                color = palette.textMuted.copy(alpha = 0.72f),
                fontFamily = FontFamily.Monospace,
                fontSize = 11.5.sp,
            )
            Spacer(Modifier.width(4.dp))
            Box(
                modifier = Modifier
                    .size(38.dp)
                    .clip(RoundedCornerShape(7.dp))
                    .clickable(onClick = onDelete),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Outlined.Close,
                    contentDescription = "Remove custom interval $tf",
                    tint = palette.textMuted,
                    modifier = Modifier.size(20.dp),
                )
            }
        }
        Box(
            modifier = Modifier
                .size(40.dp)
                .clip(RoundedCornerShape(7.dp))
                .clickable(onClick = onToggleStar),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = if (starred) Icons.Filled.Star else Icons.Outlined.StarOutline,
                contentDescription = if (starred) "Unpin $tf from toolbar" else "Pin $tf to toolbar",
                tint = if (starred) palette.warning else palette.textMuted.copy(alpha = 0.65f),
                modifier = Modifier.size(23.dp),
            )
        }
    }
}
