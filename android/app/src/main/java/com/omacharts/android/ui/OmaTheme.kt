package com.omacharts.android.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle

/** Tabular-numeral proportional sans style so prices, percentages & counters never jitter horizontally. */
val TNUM_STYLE = TextStyle(fontFeatureSettings = "tnum")

enum class OmaThemePreset(val key: String, val label: String) {
    LAVENDER_PLUM("lavender-plum", "Plum"),
    CLASSIC_DARK("classic-dark", "Dark"),
    CLASSIC_LIGHT("classic-light", "Light");

    fun next(): OmaThemePreset = when (this) {
        LAVENDER_PLUM -> CLASSIC_DARK
        CLASSIC_DARK -> CLASSIC_LIGHT
        CLASSIC_LIGHT -> LAVENDER_PLUM
    }

    companion object {
        fun fromKey(raw: String?): OmaThemePreset = when (raw) {
            "classic-dark" -> CLASSIC_DARK
            "classic-light" -> CLASSIC_LIGHT
            else -> LAVENDER_PLUM
        }
    }
}

data class OmaPalette(
    val preset: OmaThemePreset,
    val isLight: Boolean,
    val bg: Color,
    val surface: Color,
    val surfaceAlt: Color,
    val surfaceElevated: Color,
    val border: Color,
    val grid: Color,
    val text: Color,
    val textMuted: Color,
    val accent: Color,
    val accentSoft: Color,
    val onAccent: Color,
    val warning: Color,
    val up: Color,
    val down: Color,
    val vrvpUp: Color,
    val vrvpDown: Color,
    val emaSlow: Color,
)

fun paletteFor(preset: OmaThemePreset): OmaPalette = when (preset) {
    OmaThemePreset.LAVENDER_PLUM -> OmaPalette(
        preset = preset,
        isLight = false,
        bg = Color(0xFF0E0B14),
        surface = Color(0xFF15101F),
        surfaceAlt = Color(0xFF1D162B),
        surfaceElevated = Color(0xFF251D36),
        border = Color(0xFF302446),
        grid = Color(0xFF1E172C),
        text = Color(0xFFF3EEFA),
        textMuted = Color(0xFF9F92B5),
        accent = Color(0xFFC084FC),
        accentSoft = Color(0x2EC084FC),
        onAccent = Color(0xFF0E0B14),
        warning = Color(0xFFF59E0B),
        up = Color(0xFF26A69A),
        down = Color(0xFFEF5350),
        vrvpUp = Color(0xFFB198EB),
        vrvpDown = Color(0xFFD9778A),
        emaSlow = Color(0xFFFFFFFF),
    )
    OmaThemePreset.CLASSIC_DARK -> OmaPalette(
        preset = preset,
        isLight = false,
        bg = Color(0xFF0E0E11),
        surface = Color(0xFF151519),
        surfaceAlt = Color(0xFF1D1D23),
        surfaceElevated = Color(0xFF25252D),
        border = Color(0xFF2B2B34),
        grid = Color(0xFF1D1D24),
        text = Color(0xFFF2F2F5),
        textMuted = Color(0xFF9A9AA6),
        accent = Color(0xFFC084FC),
        accentSoft = Color(0x2EC084FC),
        onAccent = Color(0xFF0E0E11),
        warning = Color(0xFFF59E0B),
        up = Color(0xFF26A69A),
        down = Color(0xFFEF5350),
        vrvpUp = Color(0xFFA78BFA),
        vrvpDown = Color(0xFFE07A8F),
        emaSlow = Color(0xFFFFFFFF),
    )
    OmaThemePreset.CLASSIC_LIGHT -> OmaPalette(
        preset = preset,
        isLight = true,
        bg = Color(0xFFFFFFFF),
        surface = Color(0xFFF6F4F9),
        surfaceAlt = Color(0xFFECE8F3),
        surfaceElevated = Color(0xFFE3DDEC),
        border = Color(0xFFD6CFE3),
        grid = Color(0xFFEEEAF5),
        text = Color(0xFF17131F),
        textMuted = Color(0xFF6B627D),
        accent = Color(0xFF7E22CE),
        accentSoft = Color(0x227E22CE),
        onAccent = Color(0xFFFFFFFF),
        warning = Color(0xFFB45309),
        up = Color(0xFF089981),
        down = Color(0xFFF23645),
        vrvpUp = Color(0xFF9333EA),
        vrvpDown = Color(0xFFE11D48),
        emaSlow = Color(0xFF1E1B26),
    )
}
