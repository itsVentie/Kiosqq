mod installer;
mod manifest;
mod theme;

use eframe::egui;
use installer::{download_and_verify, InstallEvent};
use manifest::{
    apps_dir, AppEntry, InstalledApp, InstalledState, Registry, RegistryFilter, SortMode,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use theme::{KiosqqTheme, ThemeWatcher};
use tokio::runtime::Runtime;

enum IconState {
    Loading,
    Ready(egui::TextureHandle),
    Failed,
}

struct IconEvent {
    app_id: String,
    rgba: Option<(Vec<u8>, usize, usize)>,
}

struct KiosqqApp {
    registry: Registry,
    filter: RegistryFilter,
    sort_mode: SortMode,
    show_hidden: bool,
    installed: InstalledState,
    theme: KiosqqTheme,
    applied_theme: Option<KiosqqTheme>,
    theme_watcher: ThemeWatcher,
    selected_category: String,
    search: String,
    search_icon: Option<egui::TextureHandle>,
    download_icon: Option<egui::TextureHandle>,
    svg_scale_key: Option<(f32, u32)>,
    progress: HashMap<String, f32>,
    errors: HashMap<String, String>,
    icons: HashMap<String, IconState>,
    icon_requested: HashSet<String>,
    rt: Runtime,
    tx: Sender<InstallEvent>,
    rx: Receiver<InstallEvent>,
    icon_tx: Sender<IconEvent>,
    icon_rx: Receiver<IconEvent>,
    registry_tx: Sender<Result<Registry, String>>,
    registry_rx: Receiver<Result<Registry, String>>,
    registry_error: Option<String>,
    syncing: bool,
    theme_applied: bool,
}

impl KiosqqApp {
    fn theme_file_path() -> PathBuf {
        #[cfg(debug_assertions)]
        {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("theme.json")
        }
        #[cfg(not(debug_assertions))]
        {
            apps_dir()
                .parent()
                .map(|p| p.join("theme.json"))
                .unwrap_or_else(|| PathBuf::from("theme.json"))
        }
    }

    fn new() -> Self {
        let rt = Runtime::new().expect("tokio runtime");
        let (tx, rx) = mpsc::channel();
        let (icon_tx, icon_rx) = mpsc::channel();
        let (registry_tx, registry_rx) = mpsc::channel();
        let theme_path = Self::theme_file_path();
        let theme_watcher = ThemeWatcher::new(theme_path);
        theme_watcher.ensure_file();
        let theme = theme_watcher.load_or_default();
        let filter = RegistryFilter::load_or_default();
        let registry = Registry::load_best_local();

        let mut app = Self {
            registry,
            filter,
            sort_mode: SortMode::Relevant,
            show_hidden: false,
            installed: InstalledState::load(),
            theme,
            applied_theme: None,
            theme_watcher,
            selected_category: "All".into(),
            search: String::new(),
            search_icon: None,
            download_icon: None,
            svg_scale_key: None,
            progress: HashMap::new(),
            errors: HashMap::new(),
            icons: HashMap::new(),
            icon_requested: HashSet::new(),
            rt,
            tx,
            rx,
            icon_tx,
            icon_rx,
            registry_tx,
            registry_rx,
            registry_error: None,
            syncing: false,
            theme_applied: false,
        };

        app.trigger_sync();
        app
    }

    fn trigger_sync(&mut self) {
        self.syncing = true;
        let tx = self.registry_tx.clone();
        let filter = self.filter.clone();
        let manifest_url = std::env::var("KIOSQQ_REGISTRY_URL")
            .unwrap_or_else(|_| manifest::DEFAULT_REGISTRY_URL.to_string());

        self.rt.spawn(async move {
            let res =
                Registry::fetch_registry_with_fallback(&manifest_url, "itsVentie", &filter).await;
            let _ = tx.send(res);
        });
    }

    fn load_svg_texture(
        ctx: &egui::Context,
        name: &str,
        svg_bytes: &[u8],
        target_px: f32,
    ) -> Option<egui::TextureHandle> {
        let svg_text = String::from_utf8_lossy(svg_bytes).replace("currentColor", "#e8ebf0");
        let opt = resvg::usvg::Options::default();
        let tree = resvg::usvg::Tree::from_str(&svg_text, &opt).ok()?;
        let base_w = tree.size().width().max(1.0);
        let base_h = tree.size().height().max(1.0);
        let scale = (target_px.max(12.0) / base_w.max(base_h)).max(1.0);
        let w = (base_w * scale).round().max(1.0) as u32;
        let h = (base_h * scale).round().max(1.0) as u32;

        let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)?;
        let transform = resvg::tiny_skia::Transform::from_scale(w as f32 / base_w, h as f32 / base_h);
        resvg::render(&tree, transform, &mut pixmap.as_mut());

        let image = egui::ColorImage::from_rgba_premultiplied(
            [pixmap.width() as usize, pixmap.height() as usize],
            pixmap.data(),
        );
        Some(ctx.load_texture(name, image, egui::TextureOptions::LINEAR))
    }

    fn request_icon(&mut self, entry: &AppEntry, ctx: &egui::Context) {
        let Some(source) = entry
            .icon
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        else {
            return;
        };

        if !self.icon_requested.insert(entry.id.clone()) {
            return;
        }

        self.icons.insert(entry.id.clone(), IconState::Loading);
        let app_id = entry.id.clone();
        let tx = self.icon_tx.clone();
        let ctx_clone = ctx.clone();

        self.rt.spawn(async move {
            let bytes = if source.starts_with("http://") || source.starts_with("https://") {
                match reqwest::get(&source).await {
                    Ok(resp) if resp.status().is_success() => {
                        resp.bytes().await.ok().map(|b| b.to_vec())
                    }
                    _ => None,
                }
            } else {
                std::fs::read(&source).ok()
            };

            let decoded = bytes.and_then(|raw| {
                image::load_from_memory(&raw).ok().map(|img| {
                    let rgba = img.to_rgba8();
                    let (w, h) = rgba.dimensions();
                    (rgba.into_raw(), w as usize, h as usize)
                })
            });

            let _ = tx.send(IconEvent {
                app_id,
                rgba: decoded,
            });
            ctx_clone.request_repaint();
        });
    }

    fn poll_events(&mut self, ctx: &egui::Context) {
        while let Ok(res) = self.registry_rx.try_recv() {
            self.syncing = false;
            match res {
                Ok(fetched) if !fetched.apps.is_empty() => {
                    self.registry_error = None;
                    fetched.save_cache();
                    self.registry = fetched;
                    self.icon_requested.clear();
                    self.icons.clear();
                }
                Ok(_) => {
                    self.registry_error = Some("Registry returned 0 apps".into());
                }
                Err(err) => {
                    self.registry_error = Some(err);
                }
            }
        }

        while let Ok(event) = self.rx.try_recv() {
            match event {
                InstallEvent::Progress { app_id, ratio } => {
                    self.progress.insert(app_id, ratio);
                }
                InstallEvent::Finished {
                    app_id,
                    version,
                    path,
                } => {
                    self.progress.remove(&app_id);
                    self.errors.remove(&app_id);
                    let path_str = path.to_string_lossy().into_owned();
                    self.installed.apps.insert(
                        app_id,
                        InstalledApp {
                            version,
                            path: path_str,
                        },
                    );
                    let _ = self.installed.save();
                }
                InstallEvent::Error { app_id, message } => {
                    self.progress.remove(&app_id);
                    self.errors.insert(app_id, message);
                }
            }
        }

        while let Ok(ev) = self.icon_rx.try_recv() {
            match ev.rgba {
                Some((pixels, w, h)) => {
                    let color_image = egui::ColorImage::from_rgba_unmultiplied([w, h], &pixels);
                    let handle = ctx.load_texture(
                        format!("icon_{}", ev.app_id),
                        color_image,
                        egui::TextureOptions::LINEAR,
                    );
                    self.icons.insert(ev.app_id, IconState::Ready(handle));
                }
                None => {
                    self.icons.insert(ev.app_id, IconState::Failed);
                }
            }
        }
    }

    fn start_install(&mut self, entry: AppEntry) {
        if entry.url.trim().is_empty() {
            self.errors
                .insert(entry.id.clone(), "No release asset available".into());
            return;
        }
        self.errors.remove(&entry.id);
        self.progress.insert(entry.id.clone(), 0.0);
        let tx = self.tx.clone();
        self.rt.spawn(download_and_verify(entry, tx));
    }

    fn status_badge(
        ui: &mut egui::Ui,
        text: &str,
        bg: egui::Color32,
        fg: egui::Color32,
        border: egui::Color32,
        radius: f32,
        font_size: f32,
    ) {
        let pad_x = (font_size * 0.5).round().max(4.0);
        let pad_y = (font_size * 0.12).round().max(1.0);
        egui::Frame::none()
            .fill(bg)
            .stroke(egui::Stroke::new(1.0_f32, border))
            .rounding(egui::Rounding::same(radius))
            .inner_margin(egui::Margin::symmetric(pad_x, pad_y))
            .show(ui, |ui| {
                ui.label(egui::RichText::new(text).size(font_size).strong().color(fg));
            });
    }

    fn render_cover(&self, ui: &mut egui::Ui, entry: &AppEntry, side: f32) {
        let size = egui::vec2(side, side);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let radius = self.theme.button_radius.min(side * 0.12);

        ui.painter().rect(
            rect,
            egui::Rounding::same(radius),
            self.theme.bg_panel.to_color32(),
            egui::Stroke::new(1.0_f32, self.theme.border_card.to_color32()),
        );

        match self.icons.get(&entry.id) {
            Some(IconState::Ready(texture)) => {
                let inset = (side * 0.05).max(1.5);
                egui::Image::new(texture)
                    .rounding(egui::Rounding::same((radius - inset * 0.5).max(0.0)))
                    .paint_at(ui, rect.shrink(inset));
            }
            _ => {
                let letter = entry
                    .name
                    .chars()
                    .next()
                    .map(|c| c.to_uppercase().to_string())
                    .unwrap_or_else(|| "?".into());
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    letter,
                    egui::FontId::new((side * 0.38).round(), egui::FontFamily::Proportional),
                    self.theme.text_primary.to_color32(),
                );
            }
        }
    }

    fn download_icon_button(
        ui: &mut egui::Ui,
        texture: Option<&egui::TextureHandle>,
        bg: egui::Color32,
        bg_hover: egui::Color32,
        border: egui::Color32,
        border_hover: egui::Color32,
        tint: egui::Color32,
        radius: f32,
        btn_size: egui::Vec2,
        enabled: bool,
    ) -> bool {
        let (rect, response) = ui.allocate_exact_size(btn_size, egui::Sense::click());
        let hovered = enabled && response.hovered();

        ui.painter().rect(
            rect,
            egui::Rounding::same(radius),
            if hovered { bg_hover } else { bg },
            egui::Stroke::new(1.0_f32, if hovered { border_hover } else { border }),
        );

        let icon_side = (btn_size.x.min(btn_size.y) * 0.56).round().max(12.0);
        let draw_tint = if enabled {
            tint
        } else {
            tint.linear_multiply(0.45)
        };
        if let Some(tex) = texture {
            let icon_rect =
                egui::Rect::from_center_size(rect.center(), egui::vec2(icon_side, icon_side));
            egui::Image::new(tex)
                .tint(draw_tint)
                .paint_at(ui, icon_rect);
        } else {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "DL",
                egui::FontId::new((icon_side * 0.72).round(), egui::FontFamily::Monospace),
                draw_tint,
            );
        }

        let tip = if enabled {
            "Install"
        } else {
            "No release asset"
        };
        response.on_hover_text(tip).clicked() && enabled
    }
}

impl eframe::App for KiosqqApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(updated) = self.theme_watcher.poll_reload() {
            if updated != self.theme {
                self.theme = updated;
                self.theme_applied = false;
            }
        }
        if !self.theme_applied {
            self.theme.apply(ctx, self.applied_theme.as_ref());
            self.applied_theme = Some(self.theme.clone());
            self.theme_applied = true;
        }

        let ppp = ctx.pixels_per_point();
        let font_bucket = (self.theme.body_size * ppp).round() as u32;
        let scale_key = (ppp, font_bucket);
        if self.svg_scale_key != Some(scale_key) {
            let icon_px = (self.theme.button_size * 1.35 * ppp).round();
            self.search_icon = Self::load_svg_texture(
                ctx,
                "kiosqq_search_svg",
                include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/svg/search.svg")),
                icon_px,
            );
            self.download_icon = Self::load_svg_texture(
                ctx,
                "kiosqq_download_svg",
                include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/svg/download.svg")),
                icon_px * 1.15,
            );
            self.svg_scale_key = Some(scale_key);
        }

        if self.syncing || !self.progress.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }

        self.poll_events(ctx);

        let bg_app = self.theme.bg_app.to_color32();
        let bg_panel = self.theme.bg_panel.to_color32();
        let bg_card = self.theme.bg_card.to_color32();
        let bg_card_installed = self.theme.bg_card_installed.to_color32();
        let bg_card_update = self.theme.bg_card_update.to_color32();
        let border_card = self.theme.border_card.to_color32();
        let accent = self.theme.accent.to_color32();
        let accent_hover = self.theme.accent_hover.to_color32();
        let text_primary = self.theme.text_primary.to_color32();
        let text_secondary = self.theme.text_secondary.to_color32();
        let text_muted = self.theme.text_muted.to_color32();
        let card_radius = self.theme.card_radius.min(4.0);
        let btn_radius = self.theme.button_radius.min(3.0);

        let base_pad = (self.theme.body_size * 1.25).round();
        let panel_pad_v = (self.theme.small_size * 0.75).round();
        let icon_side_ui = (self.theme.button_size * 1.15).round().max(13.0);

        let sorted_apps =
            self.registry
                .filtered_sorted(&self.filter, self.sort_mode, self.show_hidden);

        egui::TopBottomPanel::top("header")
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(bg_panel)
                    .inner_margin(egui::Margin {
                        left: base_pad,
                        right: base_pad,
                        top: panel_pad_v * 1.2,
                        bottom: panel_pad_v,
                    })
                    .stroke(egui::Stroke::new(1.0_f32, border_card)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Kiosqq")
                            .size(self.theme.heading_size)
                            .strong()
                            .color(text_primary),
                    );
                    ui.add_space(ui.spacing().item_spacing.x * 0.75);
                    ui.label(
                        egui::RichText::new(format!("{} apps", sorted_apps.len()))
                            .size(self.theme.small_size)
                            .strong()
                            .color(text_muted),
                    );

                    if let Some(err) = &self.registry_error {
                        ui.add_space(ui.spacing().item_spacing.x * 0.75);
                        ui.label(
                            egui::RichText::new(err.lines().next().unwrap_or(err))
                                .size(self.theme.small_size)
                                .color(accent_hover),
                        )
                        .on_hover_text(err);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let refresh_label = if self.syncing { "Syncing..." } else { "Refresh" };
                        let refresh_btn = egui::Button::new(
                            egui::RichText::new(refresh_label)
                                .size(self.theme.small_size)
                                .strong()
                                .color(text_primary),
                        )
                        .fill(bg_card)
                        .stroke(egui::Stroke::new(1.0_f32, border_card))
                        .rounding(egui::Rounding::same(btn_radius));

                        if ui.add_enabled(!self.syncing, refresh_btn).clicked() {
                            self.trigger_sync();
                        }

                        let search_width = (ui.available_width() * 0.34).clamp(180.0, 320.0);
                        let search_frame = egui::Frame::none()
                            .fill(bg_app)
                            .stroke(egui::Stroke::new(1.0_f32, border_card))
                            .rounding(egui::Rounding::same(btn_radius))
                            .inner_margin(egui::Margin::symmetric(
                                (self.theme.small_size * 0.7).round(),
                                (self.theme.small_size * 0.35).round(),
                            ));

                        search_frame.show(ui, |ui| {
                            ui.set_width(search_width);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x =
                                    (self.theme.small_size * 0.5).round();
                                if let Some(tex) = &self.search_icon {
                                    ui.add(
                                        egui::Image::new(tex)
                                            .fit_to_exact_size(egui::vec2(icon_side_ui, icon_side_ui))
                                            .tint(text_muted),
                                    );
                                }
                                let edit_width =
                                    (ui.available_width() - ui.spacing().item_spacing.x).max(60.0);
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.search)
                                        .frame(false)
                                        .desired_width(edit_width)
                                        .hint_text("Search tools..."),
                                );
                            });
                        });
                    });
                });

                ui.add_space(ui.spacing().item_spacing.y);

                ui.horizontal_wrapped(|ui| {
                    let chip_gap = (self.theme.small_size * 0.5).round();
                    ui.spacing_mut().item_spacing = egui::vec2(chip_gap, chip_gap);

                    let all_active = self.selected_category == "All";
                    let all_btn = egui::Button::new(
                        egui::RichText::new("All")
                            .size(self.theme.button_size)
                            .strong()
                            .color(if all_active { text_primary } else { text_secondary }),
                    )
                    .fill(if all_active { accent } else { bg_card })
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        if all_active { accent_hover } else { border_card },
                    ))
                    .rounding(egui::Rounding::same(btn_radius));

                    if ui.add(all_btn).clicked() {
                        self.selected_category = "All".into();
                    }

                    for cat in &self.registry.categories {
                        let active = self.selected_category == *cat;
                        let btn = egui::Button::new(
                            egui::RichText::new(cat)
                                .size(self.theme.button_size)
                                .strong()
                                .color(if active { text_primary } else { text_secondary }),
                        )
                        .fill(if active { accent } else { bg_card })
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            if active { accent_hover } else { border_card },
                        ))
                        .rounding(egui::Rounding::same(btn_radius));

                        if ui.add(btn).clicked() {
                            self.selected_category = cat.clone();
                        }
                    }

                    ui.separator();

                    for (mode, label) in [
                        (SortMode::Relevant, "Relevant"),
                        (SortMode::ReleasesFirst, "Releases"),
                        (SortMode::NameAsc, "A-Z"),
                    ] {
                        let active = self.sort_mode == mode;
                        let btn = egui::Button::new(
                            egui::RichText::new(label)
                                .size(self.theme.small_size)
                                .strong()
                                .color(if active { text_primary } else { text_muted }),
                        )
                        .fill(if active { accent } else { bg_app })
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            if active { accent_hover } else { border_card },
                        ))
                        .rounding(egui::Rounding::same(btn_radius));

                        if ui.add(btn).clicked() {
                            self.sort_mode = mode;
                        }
                    }

                    if !self.filter.hidden.is_empty() {
                        let btn = egui::Button::new(
                            egui::RichText::new(format!("Hidden ({})", self.filter.hidden.len()))
                                .size(self.theme.small_size)
                                .strong()
                                .color(if self.show_hidden {
                                    text_primary
                                } else {
                                    text_muted
                                }),
                        )
                        .fill(if self.show_hidden { accent } else { bg_app })
                        .stroke(egui::Stroke::new(1.0_f32, border_card))
                        .rounding(egui::Rounding::same(btn_radius));

                        if ui.add(btn).clicked() {
                            self.show_hidden = !self.show_hidden;
                        }
                    }
                });
            });

        egui::TopBottomPanel::bottom("footer")
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(bg_panel)
                    .inner_margin(egui::Margin::symmetric(base_pad, panel_pad_v))
                    .stroke(egui::Stroke::new(1.0_f32, border_card)),
            )
            .show(ctx, |ui| {
                let apps_path = apps_dir();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let open_btn = egui::Button::new(
                        egui::RichText::new("Open folder")
                            .size(self.theme.small_size)
                            .strong()
                            .color(text_primary),
                    )
                    .fill(bg_card)
                    .stroke(egui::Stroke::new(1.0_f32, border_card))
                    .rounding(egui::Rounding::same(btn_radius));

                    if ui.add(open_btn).clicked() {
                        let _ = std::fs::create_dir_all(&apps_path);
                        #[cfg(target_os = "windows")]
                        let _ = Command::new("explorer").arg(&apps_path).spawn();
                        #[cfg(target_os = "macos")]
                        let _ = Command::new("open").arg(&apps_path).spawn();
                        #[cfg(target_os = "linux")]
                        let _ = Command::new("xdg-open").arg(&apps_path).spawn();
                    }

                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new("Apps dir:")
                                .size(self.theme.small_size)
                                .strong()
                                .color(text_muted),
                        );
                        ui.label(
                            egui::RichText::new(apps_path.display().to_string())
                                .size(self.theme.small_size)
                                .monospace()
                                .color(text_secondary),
                        );
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(bg_app)
                    .inner_margin(egui::Margin::same(base_pad)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("kiosqq_apps_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let query = self.search.to_lowercase();
                        let visible: Vec<AppEntry> = sorted_apps
                            .into_iter()
                            .filter(|a| {
                                (self.selected_category == "All"
                                    || a.category == self.selected_category)
                                    && (query.is_empty()
                                        || a.name.to_lowercase().contains(&query)
                                        || a.description.to_lowercase().contains(&query))
                            })
                            .collect();

                        if visible.is_empty() {
                            ui.add_space(self.theme.heading_size * 2.5);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    egui::RichText::new("No apps in this category.")
                                        .size(self.theme.heading_size * 0.85)
                                        .strong()
                                        .color(text_muted),
                                );
                            });
                            return;
                        }

                        let list_width = ui.available_width().min(self.theme.card_max_width).floor();
                        let card_pad_x = (self.theme.body_size * 1.05).round();
                        let card_pad_y = (self.theme.small_size * 0.85).round();
                        let inner_width = (list_width - card_pad_x * 2.0).max(160.0);

                        let title_size = (self.theme.body_size * 1.18).round();
                        let text_block_h = title_size
                            + self.theme.body_size
                            + ui.spacing().item_spacing.y * 0.65;
                        let cover_side = text_block_h.max(self.theme.heading_size * 2.2).round();
                        let gap = (self.theme.body_size * 0.9).round();

                        let action_h = (self.theme.button_size * 2.2).round().max(26.0);
                        let download_btn_size = egui::vec2(action_h * 1.25, action_h);

                        let mut hide_toggle_id: Option<String> = None;
                        let mut launch_target: Option<(String, PathBuf)> = None;
                        let mut install_target: Option<AppEntry> = None;

                        for entry in visible {
                            self.request_icon(&entry, ctx);

                            let installed_entry = self.installed.apps.get(&entry.id);
                            let is_installed = installed_entry.is_some();
                            let has_update = installed_entry
                                .map(|a| a.version != entry.version)
                                .unwrap_or(false);
                            let is_downloading = self.progress.contains_key(&entry.id);
                            let has_asset = !entry.url.trim().is_empty();
                            let is_hidden = self.filter.is_hidden(&entry.id);

                            let stroke_color = if has_update {
                                bg_card_update
                            } else if is_installed {
                                bg_card_installed
                            } else {
                                border_card
                            };

                            egui::Frame::none()
                                .fill(if is_hidden { bg_panel } else { bg_card })
                                .stroke(egui::Stroke::new(1.0_f32, stroke_color))
                                .rounding(egui::Rounding::same(card_radius))
                                .inner_margin(egui::Margin::symmetric(card_pad_x, card_pad_y))
                                .show(ui, |ui| {
                                    ui.set_min_width(inner_width);
                                    ui.set_max_width(inner_width);

                                    ui.horizontal(|ui| {
                                        self.render_cover(ui, &entry, cover_side);
                                        ui.add_space(gap);

                                        let reserve_right = if is_downloading {
                                            (inner_width * 0.24).clamp(130.0, 230.0)
                                        } else if is_installed {
                                            (inner_width * 0.22).clamp(120.0, 220.0)
                                        } else {
                                            download_btn_size.x + gap * 3.0
                                        };
                                        let info_width =
                                            (inner_width - cover_side - gap - reserve_right)
                                                .max(120.0);

                                        ui.allocate_ui_with_layout(
                                            egui::vec2(info_width, cover_side),
                                            egui::Layout::top_down(egui::Align::Min),
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        egui::RichText::new(&entry.name)
                                                            .size(title_size)
                                                            .strong()
                                                            .color(text_primary),
                                                    );
                                                    ui.label(
                                                        egui::RichText::new(format!(
                                                            "v{}",
                                                            entry.version
                                                        ))
                                                        .size(self.theme.small_size)
                                                        .strong()
                                                        .monospace()
                                                        .color(text_secondary),
                                                    );
                                                    if has_update {
                                                        Self::status_badge(
                                                            ui,
                                                            "UPDATE",
                                                            bg_card_update,
                                                            text_primary,
                                                            accent_hover,
                                                            btn_radius,
                                                            self.theme.small_size * 0.85,
                                                        );
                                                    } else if is_installed {
                                                        Self::status_badge(
                                                            ui,
                                                            "INSTALLED",
                                                            bg_card_installed,
                                                            text_primary,
                                                            border_card,
                                                            btn_radius,
                                                            self.theme.small_size * 0.85,
                                                        );
                                                    }
                                                });

                                                ui.add_space(ui.spacing().item_spacing.y * 0.25);
                                                ui.label(
                                                    egui::RichText::new(&entry.description)
                                                        .size(self.theme.body_size)
                                                        .color(text_secondary),
                                                );

                                                if let Some(err) = self.errors.get(&entry.id) {
                                                    ui.add_space(ui.spacing().item_spacing.y * 0.25);
                                                    ui.label(
                                                        egui::RichText::new(err)
                                                            .size(self.theme.small_size)
                                                            .color(accent_hover),
                                                    );
                                                }
                                            },
                                        );

                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                let hide_label =
                                                    if is_hidden { "Unhide" } else { "Hide" };
                                                let hide_btn = egui::Button::new(
                                                    egui::RichText::new(hide_label)
                                                        .size(self.theme.small_size)
                                                        .color(text_muted),
                                                )
                                                .fill(bg_app)
                                                .stroke(egui::Stroke::new(1.0_f32, border_card))
                                                .rounding(egui::Rounding::same(btn_radius));

                                                if ui.add(hide_btn).clicked() {
                                                    hide_toggle_id = Some(entry.id.clone());
                                                }

                                                if let Some(ratio) = self.progress.get(&entry.id) {
                                                    let bar = egui::ProgressBar::new(*ratio)
                                                        .desired_width(110.0)
                                                        .show_percentage();
                                                    ui.add(bar);
                                                } else if let Some(inst) = installed_entry {
                                                    let launch_btn = egui::Button::new(
                                                        egui::RichText::new("Launch")
                                                            .size(self.theme.button_size)
                                                            .strong()
                                                            .color(text_primary),
                                                    )
                                                    .fill(accent)
                                                    .stroke(egui::Stroke::new(1.0_f32, accent_hover))
                                                    .rounding(egui::Rounding::same(btn_radius));

                                                    if ui.add(launch_btn).clicked() {
                                                        launch_target = Some((
                                                            entry.id.clone(),
                                                            PathBuf::from(&inst.path),
                                                        ));
                                                    }

                                                    if has_update && has_asset {
                                                        let upd_btn = egui::Button::new(
                                                            egui::RichText::new("Update")
                                                                .size(self.theme.button_size)
                                                                .strong()
                                                                .color(text_primary),
                                                        )
                                                        .fill(bg_card_update)
                                                        .stroke(egui::Stroke::new(
                                                            1.0_f32,
                                                            accent_hover,
                                                        ))
                                                        .rounding(egui::Rounding::same(btn_radius));

                                                        if ui.add(upd_btn).clicked() {
                                                            install_target = Some(entry.clone());
                                                        }
                                                    }
                                                } else if Self::download_icon_button(
                                                    ui,
                                                    self.download_icon.as_ref(),
                                                    bg_app,
                                                    accent,
                                                    border_card,
                                                    accent_hover,
                                                    text_primary,
                                                    btn_radius,
                                                    download_btn_size,
                                                    has_asset,
                                                ) {
                                                    install_target = Some(entry.clone());
                                                }
                                            },
                                        );
                                    });
                                });

                            ui.add_space((self.theme.small_size * 0.65).round());
                        }

                        if let Some(id) = hide_toggle_id {
                            self.filter.toggle_hidden(&id);
                        }
                        if let Some((id, path)) = launch_target {
                            if path.exists() {
                                let mut cmd = Command::new(&path);
                                if let Some(parent) = path.parent() {
                                    cmd.current_dir(parent);
                                }
                                if let Err(e) = cmd.spawn() {
                                    self.errors.insert(id, e.to_string());
                                }
                            } else {
                                self.errors
                                    .insert(id, "Executable not found on disk".into());
                            }
                        }
                        if let Some(entry) = install_target {
                            self.start_install(entry);
                        }
                    });
            });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080.0, 720.0])
            .with_min_inner_size([740.0, 500.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Kiosqq",
        options,
        Box::new(|cc| {
            let _ = cc;
            Ok(Box::new(KiosqqApp::new()))
        }),
    )
}