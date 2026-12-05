use omacharts_core::db::{ThemeConfig, ThemePreset};
use rune::Color;
use rune::color::hex as parse_hex;
use std::path::PathBuf;
use std::process::Command;
use std::time::SystemTime;

/// Live Omarchy + Hyprland aware color & geometry theme for OmaCharts.
/// Supports Omarchy v4/v3 live sync (both dark and light themes), Classic Dark,
/// Classic Light, Lavender Plum, plus full per-color hex customization.
#[derive(Clone, Debug)]
pub struct OmaTheme {
    pub is_light: bool,
    pub bg: Color,
    pub surface: Color,
    pub surface_alt: Color,
    pub elevated: Color,
    pub border: Color,
    pub border_strong: Color,
    pub text: Color,
    pub text_muted: Color,
    pub text_dim: Color,
    pub accent: Color,
    pub accent_soft: Color,
    pub accent_fg: Color,
    pub accent_hex: String,
    pub bull: Color,
    pub bear: Color,
    pub warn: Color,
    pub grid: Color,
    pub crosshair: Color,
    pub vrvp_up: Color,
    pub vrvp_down: Color,
    pub poc: Color,
    pub corner_radius: f32,
    pub source_label: String,
    pub last_mtime: Option<SystemTime>,
    pub last_sig: Option<(PathBuf, u64, u64)>,
}

pub fn hex_color(s: &str, fallback: Color) -> Color {
    let trimmed = s.trim();
    if let Some(c) = parse_hex(trimmed) {
        return c;
    }
    if !trimmed.starts_with('#') {
        let with_hash = format!("#{trimmed}");
        if let Some(c) = parse_hex(&with_hash) {
            return c;
        }
    }
    fallback
}

pub fn c(s: &str) -> Color {
    hex_color(s, Color::WHITE)
}

/// WCAG 2.1 contrast-ratio foreground ink selector (guarantees crisp legibility on any badge/pill).
pub fn contrast_fg(bg: Color) -> Color {
    let l_bg = bg.luminance().clamp(0.0, 1.0);
    let dark = c("#0D0B14");
    let light = c("#F8FAFC");
    let c_dark = (l_bg + 0.05) / (dark.luminance() + 0.05);
    let c_light = (light.luminance() + 0.05) / (l_bg + 0.05);
    if c_dark >= c_light { dark } else { light }
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn file_signature(path: &PathBuf) -> Option<(PathBuf, u64, u64)> {
    let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
    let bytes = std::fs::read(&canon).ok()?;
    Some((canon, bytes.len() as u64, fnv1a_64(&bytes)))
}

/// Returns live `(background, accent)` swatches from Omarchy's active `colors.toml` for the Theme modal.
pub fn live_omarchy_swatches() -> (Color, Color) {
    if let Some(path) = find_omarchy_colors_path()
        && let Ok(raw) = std::fs::read_to_string(&path)
        && let Ok(table) = raw.parse::<toml::Table>()
    {
        let pick = |k: &str| table.get(k).and_then(|v| v.as_str()).and_then(|s| parse_hex(s.trim()));
        let bg = pick("background").unwrap_or_else(|| c("#14101D"));
        let acc = pick("accent")
            .or_else(|| pick("bright_magenta"))
            .or_else(|| pick("magenta"))
            .or_else(|| pick("color5"))
            .unwrap_or_else(|| c("#C084FC"));
        return (bg, acc);
    }
    (c("#14101D"), c("#C084FC"))
}

pub fn color_to_hex6(col: Color) -> String {
    let full = col.hex();
    if full.len() >= 7 {
        full[..7].to_uppercase()
    } else {
        "#C084FC".into()
    }
}

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let h = ((h % 360.0) + 360.0) % 360.0;
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = v - c;
    let (r1, g1, b1) = match (h / 60.0).floor() as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

pub fn hsv_to_hex(h: f32, s: f32, v: f32) -> String {
    let (r, g, b) = hsv_to_rgb(h, s, v);
    format!("#{r:02X}{g:02X}{b:02X}")
}

pub fn hsv_color(h: f32, s: f32, v: f32) -> Color {
    let (r, g, b) = hsv_to_rgb(h, s, v);
    Color::p3(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

pub fn hex_to_hsv(hex_str: &str) -> [f32; 3] {
    let raw = hex_str.trim().trim_start_matches('#');
    if raw.len() < 6 {
        return [270.0, 0.48, 0.98];
    }
    let r = u8::from_str_radix(&raw[0..2], 16).unwrap_or(192) as f32 / 255.0;
    let g = u8::from_str_radix(&raw[2..4], 16).unwrap_or(132) as f32 / 255.0;
    let b = u8::from_str_radix(&raw[4..6], 16).unwrap_or(252) as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d < 1e-6 {
        0.0
    } else if (max - r).abs() < 1e-6 {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if (max - g).abs() < 1e-6 {
        60.0 * (((b - r) / d) + 2.0)
    } else {
        60.0 * (((r - g) / d) + 4.0)
    };
    let s = if max < 1e-6 { 0.0 } else { d / max };
    [h, s, max]
}

impl Default for OmaTheme {
    fn default() -> Self {
        Self::classic_dark()
    }
}

impl OmaTheme {
    /// Pure neutral dark charcoal — classic pro charting feel with zero blue cast.
    pub fn classic_dark() -> Self {
        let accent = c("#E4E4E7");
        Self {
            is_light: false,
            bg: c("#0D0D10"),
            surface: c("#141418"),
            surface_alt: c("#1C1C22"),
            elevated: c("#25252D"),
            border: c("#282832"),
            border_strong: c("#3D3D4A"),
            text: c("#F1F1F4"),
            text_muted: c("#A1A1AA"),
            text_dim: c("#71717A"),
            accent,
            accent_soft: accent.alpha(0.15),
            accent_fg: contrast_fg(accent),
            accent_hex: "#E4E4E7".into(),
            bull: c("#26A69A"),
            bear: c("#EF5350"),
            warn: c("#E5A93C"),
            grid: c("#1B1B21"),
            crosshair: c("#71717A"),
            vrvp_up: c("#26A69A"),
            vrvp_down: c("#EF5350"),
            poc: c("#EF4444"),
            corner_radius: 6.0,
            source_label: "Classic Dark".into(),
            last_mtime: None,
            last_sig: None,
        }
    }

    /// Crisp paper-white TradingView classic light mode.
    pub fn classic_light() -> Self {
        let accent = c("#18181B");
        Self {
            is_light: true,
            bg: c("#FFFFFF"),
            surface: c("#F6F7F9"),
            surface_alt: c("#ECEEF2"),
            elevated: c("#E2E5EC"),
            border: c("#D5D9E2"),
            border_strong: c("#B4BBC9"),
            text: c("#131722"),
            text_muted: c("#525866"),
            text_dim: c("#7C8496"),
            accent,
            accent_soft: accent.alpha(0.11),
            accent_fg: c("#FFFFFF"),
            accent_hex: "#18181B".into(),
            bull: c("#089981"),
            bear: c("#F23645"),
            warn: c("#D97706"),
            grid: c("#ECEEF2"),
            crosshair: c("#868D9E"),
            vrvp_up: c("#089981"),
            vrvp_down: c("#F23645"),
            poc: c("#DC2626"),
            corner_radius: 6.0,
            source_label: "Classic Light".into(),
            last_mtime: None,
            last_sig: None,
        }
    }

    /// Deep plum-obsidian with soft lavender accents and lilac ink.
    pub fn lavender_plum() -> Self {
        let accent = c("#C084FC");
        Self {
            is_light: false,
            bg: c("#100C16"),
            surface: c("#171220"),
            surface_alt: c("#20182D"),
            elevated: c("#2A1F3B"),
            border: c("#332647"),
            border_strong: c("#4C386B"),
            text: c("#F3EBF9"),
            text_muted: c("#B5A3C9"),
            text_dim: c("#7E6B94"),
            accent,
            accent_soft: accent.alpha(0.18),
            accent_fg: c("#100C16"),
            accent_hex: "#C084FC".into(),
            bull: c("#34D399"),
            bear: c("#FB7185"),
            warn: c("#F5B841"),
            grid: c("#1D1628"),
            crosshair: c("#8B76A8"),
            vrvp_up: c("#B198EB"),
            vrvp_down: c("#D9778A"),
            poc: c("#F43F5E"),
            corner_radius: 7.0,
            source_label: "Lavender Plum".into(),
            last_mtime: None,
            last_sig: None,
        }
    }

    pub fn from_config(cfg: &ThemeConfig) -> Self {
        let rounding = read_hyprland_rounding().unwrap_or(6.0);
        let mut theme = match cfg.preset {
            ThemePreset::Omarchy => {
                let mut base = Self::classic_dark();
                base.corner_radius = rounding;
                if let Some(path) = find_omarchy_colors_path() {
                    base.apply_omarchy_file(&path);
                } else {
                    base.source_label = "Classic Dark (Omarchy fallback)".into();
                }
                base
            }
            ThemePreset::ClassicDark => Self::classic_dark(),
            ThemePreset::ClassicLight => Self::classic_light(),
            ThemePreset::LavenderPlum => Self::lavender_plum(),
        };
        theme.corner_radius = rounding;
        theme.apply_custom_overrides(cfg);
        theme
    }

    pub fn poll_reload(&mut self, cfg: &ThemeConfig) -> bool {
        if cfg.preset != ThemePreset::Omarchy {
            return false;
        }
        let Some(path) = find_omarchy_colors_path() else {
            return false;
        };
        let sig = file_signature(&path);
        if sig.is_some() && sig != self.last_sig {
            *self = Self::from_config(cfg);
            return true;
        }
        false
    }

    fn apply_omarchy_file(&mut self, path: &PathBuf) {
        self.last_mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        self.last_sig = file_signature(path);
        let Ok(raw) = std::fs::read_to_string(path) else {
            return;
        };
        let Ok(table) = raw.parse::<toml::Table>() else {
            return;
        };
        let pick_str = |key: &str| -> Option<&str> { table.get(key).and_then(|v| v.as_str()) };
        let pick = |key: &str| -> Option<Color> { pick_str(key).and_then(|s| parse_hex(s.trim())) };

        let bg = pick("darker_background")
            .or_else(|| pick("background"))
            .unwrap_or(self.bg);
        let base_bg = pick("background").unwrap_or(bg);
        let mode_light = pick_str("mode")
            .map(|m| m.eq_ignore_ascii_case("light"))
            .unwrap_or_else(|| base_bg.luminance() > 0.42);

        if mode_light {
            *self = Self::classic_light();
            self.last_mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
            self.last_sig = file_signature(path);
            self.bg = base_bg;
            self.surface = pick("dark_background")
                .or_else(|| pick("selection"))
                .unwrap_or_else(|| base_bg.mix(Color::BLACK, 0.035));
            self.surface_alt = base_bg.mix(Color::BLACK, 0.065);
            self.elevated = base_bg.mix(Color::BLACK, 0.10);
            self.border = base_bg.mix(Color::BLACK, 0.15);
            self.border_strong = base_bg.mix(Color::BLACK, 0.28);
            self.grid = base_bg.mix(Color::BLACK, 0.055);
        } else {
            self.is_light = false;
            self.bg = bg;
            let light_bg = pick("lighter_background")
                .or_else(|| pick("selection"))
                .unwrap_or_else(|| base_bg.mix(Color::WHITE, 0.06));
            self.surface = if bg != base_bg {
                base_bg
            } else {
                base_bg.mix(light_bg, 0.52)
            };
            self.surface_alt = light_bg;
            self.elevated = light_bg.mix(Color::WHITE, 0.06);
            self.border = light_bg.mix(Color::WHITE, 0.12);
            self.border_strong = light_bg.mix(Color::WHITE, 0.24);
            self.grid = bg.mix(light_bg, 0.42);
        }

        if let Some(fg) = pick("foreground") {
            self.text = fg;
            self.text_muted = pick("dark_foreground").unwrap_or_else(|| fg.mix(self.bg, 0.35));
            self.text_dim = pick("muted").unwrap_or_else(|| fg.mix(self.bg, 0.55));
        }

        // Honor Omarchy v4/v3 accent / magenta / color5 natively while guaranteeing AA readability
        if let Some(mut acc) = pick("accent")
            .or_else(|| pick("bright_magenta"))
            .or_else(|| pick("magenta"))
            .or_else(|| pick("color5"))
            .or_else(|| pick("color4"))
        {
            if !self.is_light && acc.luminance() < 0.16 {
                acc = acc.mix(Color::WHITE, 0.32);
            } else if self.is_light && acc.luminance() > 0.52 {
                acc = acc.mix(Color::BLACK, 0.32);
            }
            self.accent = acc;
            self.accent_soft = acc.alpha(if self.is_light { 0.14 } else { 0.22 });
            self.accent_fg = contrast_fg(acc);
            self.accent_hex = color_to_hex6(acc);
            self.vrvp_up = acc;
        }
        if let Some(red_soft) = pick("bright_red").or_else(|| pick("orange")) {
            self.vrvp_down = red_soft;
        }
        self.source_label = if self.is_light {
            "Omarchy Light (Live)".into()
        } else {
            "Omarchy Dark (Live)".into()
        };
    }

    fn apply_custom_overrides(&mut self, cfg: &ThemeConfig) {
        if let Some(hex) = &cfg.custom_bg
            && let Some(col) = parse_hex(hex.trim())
        {
            self.bg = col;
            self.is_light = col.luminance() > 0.42;
            if self.is_light {
                self.surface = col.mix(Color::BLACK, 0.04);
                self.surface_alt = col.mix(Color::BLACK, 0.08);
                self.elevated = col.mix(Color::BLACK, 0.12);
                self.border = col.mix(Color::BLACK, 0.16);
                self.border_strong = col.mix(Color::BLACK, 0.28);
                self.grid = col.mix(Color::BLACK, 0.06);
                self.text = c("#131722");
                self.text_muted = c("#525866");
                self.text_dim = c("#7C8496");
            } else {
                self.surface = col.mix(Color::WHITE, 0.035);
                self.surface_alt = col.mix(Color::WHITE, 0.068);
                self.elevated = col.mix(Color::WHITE, 0.105);
                self.border = col.mix(Color::WHITE, 0.13);
                self.border_strong = col.mix(Color::WHITE, 0.24);
                self.grid = col.mix(Color::WHITE, 0.05);
                self.text = c("#F1F1F4");
                self.text_muted = c("#A1A1AA");
                self.text_dim = c("#71717A");
            }
        }
        if let Some(hex) = &cfg.custom_surface
            && let Some(col) = parse_hex(hex.trim())
        {
            self.surface = col;
            self.surface_alt = if self.is_light {
                col.mix(Color::BLACK, 0.05)
            } else {
                col.mix(Color::WHITE, 0.045)
            };
        }
        if let Some(hex) = &cfg.custom_accent
            && let Some(col) = parse_hex(hex.trim())
        {
            self.accent = col;
            self.accent_soft = col.alpha(if self.is_light { 0.14 } else { 0.20 });
            self.accent_fg = contrast_fg(col);
            self.accent_hex = color_to_hex6(col);
        }
        if let Some(hex) = &cfg.custom_bull
            && let Some(col) = parse_hex(hex.trim())
        {
            self.bull = col;
        }
        if let Some(hex) = &cfg.custom_bear
            && let Some(col) = parse_hex(hex.trim())
        {
            self.bear = col;
        }
        if let Some(hex) = &cfg.custom_vrvp_up
            && let Some(col) = parse_hex(hex.trim())
        {
            self.vrvp_up = col;
        }
        if let Some(hex) = &cfg.custom_vrvp_down
            && let Some(col) = parse_hex(hex.trim())
        {
            self.vrvp_down = col;
        }
        if let Some(hex) = &cfg.custom_poc
            && let Some(col) = parse_hex(hex.trim())
        {
            self.poc = col;
        }
    }
}

fn find_omarchy_colors_path() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(state_dir) = dirs::state_dir() {
        candidates.push(state_dir.join("omarchy/current/theme/colors.toml"));
    }
    if let Some(home) = dirs::home_dir() {
        candidates.push(home.join(".local/state/omarchy/current/theme/colors.toml"));
        candidates.push(home.join(".config/omarchy/current/theme/colors.toml"));
    }
    candidates.into_iter().find(|p| p.exists())
}

fn read_hyprland_rounding() -> Option<f32> {
    let out = Command::new("hyprctl")
        .args(["getoption", "decoration:rounding", "-j"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let int_val = val.get("int")?.as_i64()?;
    Some((int_val as f32).clamp(0.0, 14.0))
}
