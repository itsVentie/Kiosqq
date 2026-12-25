use eframe::egui;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub fn to_color32(&self) -> egui::Color32 {
        egui::Color32::from_rgb(self.r, self.g, self.b)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KiosqqTheme {
    pub bg_app: Rgb,
    pub bg_panel: Rgb,
    pub bg_card: Rgb,
    pub bg_card_installed: Rgb,
    pub bg_card_update: Rgb,
    pub border_card: Rgb,
    pub accent: Rgb,
    pub accent_hover: Rgb,
    pub text_primary: Rgb,
    pub text_secondary: Rgb,
    pub text_muted: Rgb,
    pub card_radius: f32,
    pub button_radius: f32,
    pub card_max_width: f32,
    pub heading_size: f32,
    pub body_size: f32,
    pub button_size: f32,
    pub small_size: f32,
    pub font_path: Option<String>,
    pub mono_font_path: Option<String>,
}

impl Default for KiosqqTheme {
    fn default() -> Self {
        Self {
            bg_app: Rgb { r: 17, g: 18, b: 21 },
            bg_panel: Rgb { r: 23, g: 24, b: 28 },
            bg_card: Rgb { r: 30, g: 32, b: 37 },
            bg_card_installed: Rgb { r: 62, g: 76, b: 96 },
            bg_card_update: Rgb { r: 58, g: 106, b: 86 },
            border_card: Rgb { r: 54, g: 58, b: 66 },
            accent: Rgb { r: 76, g: 88, b: 106 },
            accent_hover: Rgb { r: 102, g: 118, b: 140 },
            text_primary: Rgb { r: 244, g: 246, b: 250 },
            text_secondary: Rgb { r: 196, g: 202, b: 212 },
            text_muted: Rgb { r: 146, g: 153, b: 166 },
            card_radius: 4.0,
            button_radius: 3.0,
            card_max_width: 960.0,
            heading_size: 18.0,
            body_size: 13.5,
            button_size: 13.0,
            small_size: 12.0,
            font_path: None,
            mono_font_path: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ThemeWatcher {
    pub path: PathBuf,
    pub last_modified: Option<SystemTime>,
    pub last_check: SystemTime,
}

impl ThemeWatcher {
    pub fn new(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref().to_path_buf();
        let last_modified = Self::read_mtime(&path);
        Self {
            path,
            last_modified,
            last_check: SystemTime::now(),
        }
    }

    fn read_mtime(path: &Path) -> Option<SystemTime> {
        std::fs::metadata(path).ok()?.modified().ok()
    }

    pub fn ensure_file(&self) {
        if !self.path.exists() {
            if let Some(parent) = self.path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string_pretty(&KiosqqTheme::default()) {
                let _ = std::fs::write(&self.path, json);
            }
        }
    }

    pub fn load_or_default(&self) -> KiosqqTheme {
        std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|raw| serde_json::from_str::<KiosqqTheme>(&raw).ok())
            .unwrap_or_default()
    }

    pub fn poll_reload(&mut self) -> Option<KiosqqTheme> {
        if self.last_check.elapsed().ok()?.as_millis() < 500 {
            return None;
        }
        self.last_check = SystemTime::now();

        let current = Self::read_mtime(&self.path)?;
        if self.last_modified != Some(current) {
            let raw = std::fs::read_to_string(&self.path).ok()?;
            let parsed = serde_json::from_str::<KiosqqTheme>(&raw).ok()?;
            self.last_modified = Some(current);
            Some(parsed)
        } else {
            None
        }
    }
}

fn system_ui_font_candidates() -> &'static [&'static str] {
    #[cfg(target_os = "windows")]
    {
        &[
            "C:\\Windows\\Fonts\\segoeuib.ttf",
            "C:\\Windows\\Fonts\\segoeui.ttf",
            "C:\\Windows\\Fonts\\arialbd.ttf",
            "C:\\Windows\\Fonts\\arial.ttf",
        ]
    }
    #[cfg(target_os = "macos")]
    {
        &[
            "/System/Library/Fonts/SFNS.ttf",
            "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
            "/Library/Fonts/Arial.ttf",
        ]
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        &[
            "/usr/share/fonts/truetype/noto/NotoSans-SemiBold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        ]
    }
}

fn system_mono_font_candidates() -> &'static [&'static str] {
    #[cfg(target_os = "windows")]
    {
        &[
            "C:\\Windows\\Fonts\\CascadiaMono.ttf",
            "C:\\Windows\\Fonts\\CascadiaCode.ttf",
            "C:\\Windows\\Fonts\\consolab.ttf",
            "C:\\Windows\\Fonts\\consola.ttf",
        ]
    }
    #[cfg(target_os = "macos")]
    {
        &[
            "/System/Library/Fonts/SFNSMono.ttf",
            "/System/Library/Fonts/Menlo.ttc",
        ]
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationMono-Bold.ttf",
        ]
    }
}

fn read_first_existing_font(explicit: &Option<String>, candidates: &[&str]) -> Option<Vec<u8>> {
    if let Some(path) = explicit.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if let Ok(bytes) = std::fs::read(path) {
            return Some(bytes);
        }
    }
    for candidate in candidates {
        if let Ok(bytes) = std::fs::read(candidate) {
            return Some(bytes);
        }
    }
    None
}

impl KiosqqTheme {
    pub fn apply(&self, ctx: &egui::Context, previous: Option<&KiosqqTheme>) {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = self.bg_app.to_color32();
        visuals.window_fill = self.bg_app.to_color32();
        visuals.extreme_bg_color = self.bg_panel.to_color32();
        visuals.faint_bg_color = self.bg_card.to_color32();

        visuals.widgets.noninteractive.bg_fill = self.bg_card.to_color32();
        visuals.widgets.noninteractive.bg_stroke =
            egui::Stroke::new(1.0_f32, self.border_card.to_color32());
        visuals.widgets.noninteractive.fg_stroke =
            egui::Stroke::new(1.0_f32, self.text_secondary.to_color32());
        visuals.widgets.noninteractive.rounding = egui::Rounding::same(self.card_radius);
        visuals.widgets.noninteractive.expansion = 0.0;

        visuals.widgets.inactive.bg_fill = self.bg_card.to_color32();
        visuals.widgets.inactive.bg_stroke =
            egui::Stroke::new(1.0_f32, self.border_card.to_color32());
        visuals.widgets.inactive.fg_stroke =
            egui::Stroke::new(1.0_f32, self.text_primary.to_color32());
        visuals.widgets.inactive.rounding = egui::Rounding::same(self.button_radius);
        visuals.widgets.inactive.expansion = 0.0;

        visuals.widgets.hovered.bg_fill = self.accent.to_color32();
        visuals.widgets.hovered.bg_stroke =
            egui::Stroke::new(1.0_f32, self.accent_hover.to_color32());
        visuals.widgets.hovered.fg_stroke =
            egui::Stroke::new(1.0_f32, self.text_primary.to_color32());
        visuals.widgets.hovered.rounding = egui::Rounding::same(self.button_radius);
        visuals.widgets.hovered.expansion = 0.0;

        visuals.widgets.active.bg_fill = self.accent_hover.to_color32();
        visuals.widgets.active.bg_stroke =
            egui::Stroke::new(1.0_f32, self.text_primary.to_color32());
        visuals.widgets.active.fg_stroke =
            egui::Stroke::new(1.0_f32, self.text_primary.to_color32());
        visuals.widgets.active.rounding = egui::Rounding::same(self.button_radius);
        visuals.widgets.active.expansion = 0.0;

        visuals.widgets.open.expansion = 0.0;

        visuals.selection.bg_fill = self.accent.to_color32();
        visuals.selection.stroke = egui::Stroke::new(1.0_f32, self.text_primary.to_color32());

        ctx.set_visuals(visuals);

        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 5.0);
        style.spacing.window_margin = egui::Margin::same(14.0);
        style.text_styles.insert(
            egui::TextStyle::Heading,
            egui::FontId::new(self.heading_size, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::new(self.body_size, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::new(self.button_size, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Small,
            egui::FontId::new(self.small_size, egui::FontFamily::Proportional),
        );
        ctx.set_style(style);

        let fonts_changed = previous
            .map(|p| p.font_path != self.font_path || p.mono_font_path != self.mono_font_path)
            .unwrap_or(true);

        if fonts_changed {
            let mut fonts = egui::FontDefinitions::default();
            if let Some(bytes) =
                read_first_existing_font(&self.font_path, system_ui_font_candidates())
            {
                fonts.font_data.insert(
                    "system_ui".to_owned(),
                    Arc::new(egui::FontData::from_owned(bytes)),
                );
                fonts
                    .families
                    .entry(egui::FontFamily::Proportional)
                    .or_default()
                    .insert(0, "system_ui".to_owned());
            }
            if let Some(bytes) =
                read_first_existing_font(&self.mono_font_path, system_mono_font_candidates())
            {
                fonts.font_data.insert(
                    "system_mono".to_owned(),
                    Arc::new(egui::FontData::from_owned(bytes)),
                );
                fonts
                    .families
                    .entry(egui::FontFamily::Monospace)
                    .or_default()
                    .insert(0, "system_mono".to_owned());
            }
            ctx.set_fonts(fonts);
        }
    }
}