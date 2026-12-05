package com.omacharts.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.DRAWING_PALETTE_HEX
import com.omacharts.android.data.parseHexColor

/** Clean tonal button chip shared across indicators, alarms, and settings sheets. */
@Composable
fun SmallPillChip(
    label: String,
    active: Boolean,
    palette: OmaPalette,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .defaultMinSize(minWidth = 38.dp, minHeight = 36.dp)
            .clip(RoundedCornerShape(8.dp))
            .background(if (active) palette.accentSoft else palette.surfaceAlt.copy(alpha = 0.7f))
            .border(
                width = 0.75.dp,
                color = if (active) palette.accent.copy(alpha = 0.55f) else palette.border.copy(alpha = 0.65f),
                shape = RoundedCornerShape(8.dp),
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 7.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = if (active) palette.accent else palette.textMuted,
            fontSize = 13.sp,
            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Linear/Phantom-style segmented pill bar for top-level sheet tabs and theme pickers. */
@Composable
internal fun OmaSegmentedBar(
    options: List<String>,
    selectedIndex: Int,
    palette: OmaPalette,
    modifier: Modifier = Modifier,
    onSelect: (Int) -> Unit,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(10.dp))
            .background(palette.surfaceAlt)
            .border(0.75.dp, palette.border.copy(alpha = 0.75f), RoundedCornerShape(10.dp))
            .padding(3.dp),
        horizontalArrangement = Arrangement.spacedBy(3.dp),
    ) {
        options.forEachIndexed { idx, label ->
            val selected = idx == selectedIndex
            Box(
                modifier = Modifier
                    .weight(1f)
                    .height(36.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .background(if (selected) palette.surfaceElevated else Color.Transparent)
                    .then(
                        if (selected) {
                            Modifier.border(0.75.dp, palette.accent.copy(alpha = 0.45f), RoundedCornerShape(8.dp))
                        } else {
                            Modifier
                        },
                    )
                    .clickable { onSelect(idx) },
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = label,
                    color = if (selected) palette.accent else palette.textMuted,
                    fontSize = 13.sp,
                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

@Composable
internal fun SettingSwitch(
    label: String,
    checked: Boolean,
    palette: OmaPalette,
    onToggle: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = 46.dp)
            .clickable { onToggle(!checked) },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = palette.text, fontSize = 15.sp, modifier = Modifier.weight(1f))
        Switch(
            checked = checked,
            onCheckedChange = onToggle,
            colors = SwitchDefaults.colors(
                checkedThumbColor = palette.onAccent,
                checkedTrackColor = palette.accent,
                uncheckedThumbColor = palette.textMuted,
                uncheckedTrackColor = palette.surfaceAlt,
                uncheckedBorderColor = palette.border,
            ),
        )
    }
}

@Composable
internal fun IntStepperRow(
    label: String,
    value: Int,
    minV: Int,
    maxV: Int,
    step: Int,
    palette: OmaPalette,
    onChange: (Int) -> Unit,
) {
    val canDec = value > minV
    val canInc = value < maxV
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = 44.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(label, color = palette.text, fontSize = 14.5.sp, modifier = Modifier.weight(1f))
        Row(
            modifier = Modifier
                .clip(RoundedCornerShape(9.dp))
                .background(palette.surfaceAlt)
                .border(0.75.dp, palette.border, RoundedCornerShape(9.dp)),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .size(38.dp, 36.dp)
                    .clickable(enabled = canDec) { onChange((value - step).coerceIn(minV, maxV)) },
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = "−",
                    color = if (canDec) palette.text else palette.textMuted.copy(alpha = 0.35f),
                    fontSize = 16.sp,
                    fontWeight = FontWeight.SemiBold,
                )
            }
            Text(
                text = "$value",
                color = palette.text,
                style = TNUM_STYLE,
                fontWeight = FontWeight.Bold,
                fontSize = 14.5.sp,
                textAlign = TextAlign.Center,
                modifier = Modifier.widthIn(min = 42.dp).padding(horizontal = 4.dp),
            )
            Box(
                modifier = Modifier
                    .size(38.dp, 36.dp)
                    .clickable(enabled = canInc) { onChange((value + step).coerceIn(minV, maxV)) },
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = "+",
                    color = if (canInc) palette.text else palette.textMuted.copy(alpha = 0.35f),
                    fontSize = 16.sp,
                    fontWeight = FontWeight.SemiBold,
                )
            }
        }
    }
}

@Composable
internal fun DoubleStepperRow(
    label: String,
    value: Double,
    minV: Double,
    maxV: Double,
    step: Double,
    palette: OmaPalette,
    onChange: (Double) -> Unit,
) {
    val canDec = value > minV + 1e-6
    val canInc = value < maxV - 1e-6
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = 44.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(label, color = palette.text, fontSize = 14.5.sp, modifier = Modifier.weight(1f))
        Row(
            modifier = Modifier
                .clip(RoundedCornerShape(9.dp))
                .background(palette.surfaceAlt)
                .border(0.75.dp, palette.border, RoundedCornerShape(9.dp)),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .size(38.dp, 36.dp)
                    .clickable(enabled = canDec) { onChange((value - step).coerceIn(minV, maxV)) },
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = "−",
                    color = if (canDec) palette.text else palette.textMuted.copy(alpha = 0.35f),
                    fontSize = 16.sp,
                    fontWeight = FontWeight.SemiBold,
                )
            }
            Text(
                text = "%.2f".format(value),
                color = palette.text,
                style = TNUM_STYLE,
                fontWeight = FontWeight.Bold,
                fontSize = 14.5.sp,
                textAlign = TextAlign.Center,
                modifier = Modifier.widthIn(min = 52.dp).padding(horizontal = 4.dp),
            )
            Box(
                modifier = Modifier
                    .size(38.dp, 36.dp)
                    .clickable(enabled = canInc) { onChange((value + step).coerceIn(minV, maxV)) },
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = "+",
                    color = if (canInc) palette.text else palette.textMuted.copy(alpha = 0.35f),
                    fontSize = 16.sp,
                    fontWeight = FontWeight.SemiBold,
                )
            }
        }
    }
}

@Composable
internal fun ColorSwatchesRow(
    activeHex: String,
    palette: OmaPalette,
    onSelect: (String) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        DRAWING_PALETTE_HEX.forEach { hex ->
            val sel = activeHex.equals(hex, ignoreCase = true)
            Box(
                modifier = Modifier
                    .size(40.dp)
                    .clip(CircleShape)
                    .clickable { onSelect(hex) },
                contentAlignment = Alignment.Center,
            ) {
                Box(
                    modifier = Modifier
                        .size(30.dp)
                        .clip(CircleShape)
                        .background(Color(parseHexColor(hex)))
                        .border(if (sel) 2.5.dp else 1.dp, if (sel) palette.text else palette.border, CircleShape),
                )
            }
        }
    }
}
