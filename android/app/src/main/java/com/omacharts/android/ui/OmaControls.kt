package com.omacharts.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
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
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.DRAWING_PALETTE_HEX
import com.omacharts.android.data.parseHexColor

/** Clean flat borderless button chip shared across indicators, alarms, and settings sheets. */
@Composable
fun SmallPillChip(
    label: String,
    active: Boolean,
    palette: OmaPalette,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(6.dp))
            .background(if (active) palette.accentSoft else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 11.dp, vertical = 7.dp),
    ) {
        Text(
            text = label,
            color = if (active) palette.accent else palette.textMuted,
            fontSize = 13.5.sp,
            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
            maxLines = 1,
        )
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
            .clickable { onToggle(!checked) },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = palette.text, fontSize = 15.sp, modifier = Modifier.weight(1f))
        Switch(
            checked = checked,
            onCheckedChange = onToggle,
            colors = SwitchDefaults.colors(
                checkedThumbColor = Color.White,
                checkedTrackColor = palette.accent,
                uncheckedThumbColor = palette.textMuted,
                uncheckedTrackColor = palette.surfaceAlt,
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
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(label, color = palette.text, fontSize = 14.5.sp, modifier = Modifier.weight(1f))
        SmallPillChip("−", false, palette) { onChange((value - step).coerceIn(minV, maxV)) }
        Text("$value", color = palette.text, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold, fontSize = 15.sp)
        SmallPillChip("+", false, palette) { onChange((value + step).coerceIn(minV, maxV)) }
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
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(label, color = palette.text, fontSize = 14.5.sp, modifier = Modifier.weight(1f))
        SmallPillChip("−", false, palette) { onChange((value - step).coerceIn(minV, maxV)) }
        Text("%.2f".format(value), color = palette.text, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold, fontSize = 15.sp)
        SmallPillChip("+", false, palette) { onChange((value + step).coerceIn(minV, maxV)) }
    }
}

@Composable
internal fun ColorSwatchesRow(
    activeHex: String,
    palette: OmaPalette,
    onSelect: (String) -> Unit,
) {
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        DRAWING_PALETTE_HEX.forEach { hex ->
            val sel = activeHex.equals(hex, ignoreCase = true)
            Box(
                modifier = Modifier
                    .size(30.dp)
                    .clip(CircleShape)
                    .background(Color(parseHexColor(hex)))
                    .border(if (sel) 2.5.dp else 1.dp, if (sel) palette.text else palette.border, CircleShape)
                    .clickable { onSelect(hex) },
            )
        }
    }
}
