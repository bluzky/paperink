//! The settings window (egui), run as its own process: `paperink --settings`.
//!
//! eframe wants to own the event loop and can't be started twice in one process, so the window
//! lives apart from the tray app. It edits `settings.json` and tells the tray app to reload at
//! once (`Host::settings_saved`); it also picks up changes the tray app makes (shortcut,
//! schedule, menu) by watching the file.

use crate::hotkey::HotKey;
use crate::icon;
use crate::model::{Settings, PAPER_SWATCHES};
use crate::schedule::{self, Action, ScheduleRule};
use crate::store;
use eframe::egui::{self, Color32, RichText, Sense, Stroke, StrokeKind, Ui};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

pub const TITLE: &str = "Paperink Settings";

/// What the window needs from the platform.
pub trait Host {
    /// Called after each save, so the tray app applies it now rather than on its next poll.
    fn settings_saved(&self) {}
    /// Whether the tray app is running (the window warns if it isn't).
    fn tray_running(&self) -> bool {
        true
    }
    fn start_tray(&self) {}
    /// None if the platform has no such setting.
    fn launch_at_login(&self) -> Option<bool> {
        None
    }
    fn set_launch_at_login(&self, _on: bool) {}
    fn open(&self, path: &Path);
    fn local_day_and_minute(&self) -> (i64, u32);
}

pub fn run(path: PathBuf, host: Box<dyn Host>) -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default().with_title(TITLE);
    if let Some((rgba, width, height)) = icon::rgba(256) {
        viewport = viewport.with_icon(egui::IconData { rgba, width, height });
    }
    let options = eframe::NativeOptions {
        viewport: viewport
            .with_inner_size([480.0, 640.0])
            .with_min_inner_size([420.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(TITLE, options, Box::new(move |_| Ok(Box::new(SettingsApp::new(path, host)))))
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    General,
    Appearance,
    About,
}

struct SettingsApp {
    path: PathBuf,
    host: Box<dyn Host>,
    settings: Settings,
    /// What is on disk, as far as we know; `settings` differing from it means unsaved edits.
    saved: Settings,
    stamp: Option<SystemTime>,
    load_error: Option<String>,
    last_save: Instant,
    last_poll: Instant,
    tray_running: bool,
    launch_at_login: Option<bool>,
    tab: Tab,
    hotkey_text: String,
    hotkey_error: Option<String>,
    recording: bool,
    /// Name typed for "Save as new", while that editor is open.
    new_name: Option<String>,
    /// (preset being renamed, name typed so far).
    renaming: Option<(String, String)>,
    /// The app icon for the About tab, uploaded on first use.
    icon: Option<egui::TextureHandle>,
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

impl SettingsApp {
    fn new(path: PathBuf, host: Box<dyn Host>) -> Self {
        let (mut settings, load_error) = match store::load(&path) {
            Ok(s) => (s, None),
            Err(_) if !path.exists() => (Settings::default(), None),
            Err(e) => (Settings::default(), Some(e)),
        };
        settings.sanitize();
        let saved = if load_error.is_none() && !path.exists() {
            Settings { enabled: !settings.enabled, ..settings.clone() } // forces a first save
        } else {
            settings.clone()
        };
        SettingsApp {
            stamp: modified(&path),
            tray_running: host.tray_running(),
            launch_at_login: host.launch_at_login(),
            hotkey_text: settings.hot_key.clone(),
            path,
            host,
            saved,
            settings,
            load_error,
            last_save: Instant::now() - Duration::from_secs(1),
            last_poll: Instant::now(),
            tab: Tab::Appearance,
            hotkey_error: None,
            recording: false,
            new_name: None,
            renaming: None,
            icon: None,
        }
    }

    /// Picks up edits made by the tray app or by hand.
    fn poll(&mut self) {
        if self.last_poll.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.last_poll = Instant::now();
        self.tray_running = self.host.tray_running();
        let stamp = modified(&self.path);
        if stamp.is_none() || stamp == self.stamp {
            return;
        }
        self.stamp = stamp;
        match store::load(&self.path) {
            Ok(mut s) => {
                s.sanitize();
                if self.settings == self.saved {
                    self.settings = s.clone();
                    if !self.recording {
                        self.hotkey_text = s.hot_key.clone();
                    }
                }
                self.saved = s;
                self.load_error = None;
            }
            Err(e) => self.load_error = Some(e),
        }
    }

    /// Saves edits, at most every 50 ms while a slider is being dragged.
    fn save_if_changed(&mut self, ctx: &egui::Context) {
        if self.load_error.is_some() || self.settings == self.saved {
            return;
        }
        let wait = Duration::from_millis(50).saturating_sub(self.last_save.elapsed());
        if !wait.is_zero() {
            ctx.request_repaint_after(wait);
            return;
        }
        // The tray app owns the schedule bookkeeping; keep its latest value.
        if let Ok(disk) = store::load(&self.path) {
            self.settings.schedule_last_applied = disk.schedule_last_applied;
        }
        if store::save(&self.path, &self.settings).is_ok() {
            self.stamp = modified(&self.path);
            self.saved = self.settings.clone();
            self.last_save = Instant::now();
            self.host.settings_saved();
        }
    }

    fn commit_hotkey_text(&mut self) {
        match HotKey::parse(&self.hotkey_text) {
            Ok(k) => {
                self.settings.hot_key = k.map(|k| k.display()).unwrap_or_default();
                self.hotkey_text = self.settings.hot_key.clone();
                self.hotkey_error = None;
            }
            Err(e) => self.hotkey_error = Some(e),
        }
    }

    /// While recording, the next key press with modifiers becomes the shortcut. Esc cancels.
    fn capture_hotkey(&mut self, ctx: &egui::Context) {
        let pressed: Vec<(egui::Key, egui::Modifiers)> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                    _ => None,
                })
                .collect()
        });
        for (key, m) in pressed {
            if key == egui::Key::Escape {
                self.recording = false;
                self.hotkey_error = None;
                return;
            }
            let mut text = String::new();
            if m.ctrl {
                text += "Ctrl+";
            }
            if m.alt {
                text += "Alt+";
            }
            if m.shift {
                text += "Shift+";
            }
            text += key.name();
            match HotKey::parse(&text) {
                Ok(k) => {
                    self.settings.hot_key = k.map(|k| k.display()).unwrap_or_default();
                    self.hotkey_text = self.settings.hot_key.clone();
                    self.hotkey_error = None;
                    self.recording = false;
                }
                Err(e) => self.hotkey_error = Some(e),
            }
        }
    }
}

impl eframe::App for SettingsApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        if self.recording {
            self.capture_hotkey(ctx);
        }

        egui::TopBottomPanel::top("tabs").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for (tab, name) in [(Tab::General, "General"), (Tab::Appearance, "Appearance"), (Tab::About, "About")] {
                    ui.selectable_value(&mut self.tab, tab, RichText::new(name).size(15.0));
                }
            });
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            if !self.tray_running {
                banner(ui, "Paperink isn't running, so changes won't show on screen.", |ui| {
                    if ui.button("Start Paperink").clicked() {
                        self.host.start_tray();
                    }
                });
            }
            if let Some(e) = self.load_error.clone() {
                banner(ui, &format!("{e}\nFix the file, or replace it with the settings shown here."), |ui| {
                    if ui.button("Replace settings file").clicked() {
                        self.load_error = None;
                        self.saved.enabled = !self.settings.enabled; // forces a save
                    }
                    if ui.button("Open file").clicked() {
                        self.host.open(&self.path);
                    }
                });
            }
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.add_enabled_ui(self.load_error.is_none(), |ui| match self.tab {
                    Tab::General => self.general(ui),
                    Tab::Appearance => self.appearance(ui),
                    Tab::About => self.about(ui),
                });
            });
        });

        self.save_if_changed(ctx);
        ctx.request_repaint_after(Duration::from_millis(500)); // keep polling the file
    }
}

fn banner(ui: &mut Ui, text: &str, buttons: impl FnOnce(&mut Ui)) {
    egui::Frame::group(ui.style())
        .fill(ui.visuals().warn_fg_color.gamma_multiply(0.12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(text);
            ui.horizontal(buttons);
        });
    ui.add_space(6.0);
}

fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    ui.add_space(10.0);
    ui.label(RichText::new(title).strong().size(14.0));
    ui.add_space(2.0);
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
}

fn hint(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).small().weak());
}

fn warn(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).small().color(ui.visuals().warn_fg_color));
}

fn percent(ui: &mut Ui, value: &mut f64, range: std::ops::RangeInclusive<f64>) {
    ui.add(
        egui::Slider::new(value, range)
            .custom_formatter(|v, _| format!("{:.0}%", v * 100.0))
            .custom_parser(|s| s.trim().trim_end_matches('%').trim().parse::<f64>().ok().map(|v| v / 100.0)),
    );
}

fn plain(ui: &mut Ui, value: &mut f64, range: std::ops::RangeInclusive<f64>) {
    ui.add(egui::Slider::new(value, range).fixed_decimals(2));
}

impl SettingsApp {
    fn general(&mut self, ui: &mut Ui) {
        section(ui, "Filter", |ui| {
            ui.checkbox(&mut self.settings.enabled, "Show the e-ink look");
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Shortcut");
                if self.recording {
                    ui.label(RichText::new("Press the new shortcut… (Esc cancels)").italics());
                    if ui.button("Cancel").clicked() {
                        self.recording = false;
                        self.hotkey_error = None;
                    }
                } else {
                    let r = ui.add(egui::TextEdit::singleline(&mut self.hotkey_text)
                        .desired_width(160.0)
                        .hint_text("None"));
                    if r.lost_focus() {
                        self.commit_hotkey_text();
                    }
                    if ui.button("Record").clicked() {
                        self.recording = true;
                        self.hotkey_error = None;
                    }
                    if !self.settings.hot_key.is_empty() && ui.button("Clear").clicked() {
                        self.settings.hot_key.clear();
                        self.hotkey_text.clear();
                        self.hotkey_error = None;
                    }
                }
            });
            match &self.hotkey_error {
                Some(e) => warn(ui, &format!("Can't use that: {e}.")),
                None => hint(ui, "Turns the filter on and off from any app. Type a Win+ shortcut, since Record can't see the Windows key."),
            }
        });

        if let Some(on) = self.launch_at_login {
            section(ui, "Startup", |ui| {
                let mut v = on;
                if ui.checkbox(&mut v, "Start Paperink when you sign in").changed() {
                    self.host.set_launch_at_login(v);
                    self.launch_at_login = self.host.launch_at_login();
                }
            });
        }

        section(ui, "Schedule", |ui| self.schedule(ui));
    }

    fn schedule(&mut self, ui: &mut Ui) {
        ui.checkbox(&mut self.settings.schedule_enabled, "Change the look at set times every day");
        hint(ui, "Each rule applies once at its time. A change you make afterwards stays until the next rule.");
        ui.add_space(4.0);

        let mut choices: Vec<String> = self.settings.all_presets().into_iter().map(|p| p.name).collect();
        choices.push("Off".into());
        let (day, minute) = self.host.local_day_and_minute();
        let active = schedule::active_rule(&self.settings.schedule_rules, day, minute)
            .and_then(|(r, _)| self.settings.schedule_rules.iter().position(|x| std::ptr::eq(x, r)));

        let mut remove = None;
        ui.add_enabled_ui(self.settings.schedule_enabled, |ui| {
            for (i, rule) in self.settings.schedule_rules.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let m = rule.minute_of_day();
                    let (mut h, mut mm) = m.map(|m| (m / 60, m % 60)).unwrap_or((0, 0));
                    let fmt = |v: f64, _: std::ops::RangeInclusive<usize>| format!("{:02}", v as u32);
                    let a = ui.add(egui::DragValue::new(&mut h).range(0..=23).speed(0.1).custom_formatter(fmt));
                    ui.label(":");
                    let b = ui.add(egui::DragValue::new(&mut mm).range(0..=59).speed(0.2).custom_formatter(fmt));
                    if a.changed() || b.changed() {
                        rule.time = format!("{h:02}:{mm:02}");
                    }
                    if m.is_none() {
                        warn(ui, &format!("“{}” isn't a time", rule.time));
                    }

                    let shown = match rule.action() {
                        Action::Off => "Off".to_string(),
                        Action::Preset(n) => n,
                    };
                    egui::ComboBox::from_id_salt(("rule", i)).selected_text(&shown).width(150.0).show_ui(ui, |ui| {
                        for c in &choices {
                            if ui.selectable_label(*c == shown, c).clicked() {
                                rule.action = if c == "Off" { Action::OFF.into() } else { c.clone() };
                            }
                        }
                    });
                    if ui.small_button("Remove").clicked() {
                        remove = Some(i);
                    }
                    if Some(i) == active {
                        ui.label(RichText::new("now").small().strong());
                    }
                });
            }
        });
        if let Some(i) = remove {
            self.settings.schedule_rules.remove(i);
        }
        if ui.button("Add rule").clicked() {
            let last = self.settings.schedule_rules.iter().filter_map(ScheduleRule::minute_of_day).max();
            let at = last.map(|m| (m + 60).min(23 * 60 + 59)).unwrap_or(8 * 60);
            self.settings.schedule_rules.push(ScheduleRule {
                time: format!("{:02}:{:02}", at / 60, at % 60),
                action: "Default".into(),
            });
            self.settings.schedule_enabled = true;
        }
    }

    fn appearance(&mut self, ui: &mut Ui) {
        if !self.settings.enabled {
            banner(ui, "The filter is off, so these changes won't show yet.", |ui| {
                if ui.button("Turn it on").clicked() {
                    self.settings.enabled = true;
                }
            });
        }
        section(ui, "Preset", |ui| self.presets(ui));
        section(ui, "Look", |ui| {
            egui::Grid::new("look").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                let s = &mut self.settings;
                ui.label("Saturation");
                percent(ui, &mut s.saturation, 0.0..=1.0);
                ui.end_row();
                ui.label("Black level");
                plain(ui, &mut s.black_level, 0.0..=0.3);
                ui.end_row();
                ui.label("Grain intensity");
                plain(ui, &mut s.grain, 0.0..=0.25);
                ui.end_row();
                ui.label("Grain density");
                percent(ui, &mut s.grain_density, 0.5..=2.0);
                ui.end_row();
                ui.label("Paper");
                ui.horizontal(|ui| self.paper(ui));
                ui.end_row();
            });
        });
    }

    fn paper(&mut self, ui: &mut Ui) {
        let accent = ui.visuals().selection.stroke.color;
        let outline = ui.visuals().widgets.noninteractive.bg_stroke.color;
        for hex in PAPER_SWATCHES {
            let (rect, r) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::click());
            let color = Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
            let selected = self.settings.is_paper(hex);
            ui.painter().rect_filled(rect, 4.0, color);
            let stroke = if selected { Stroke::new(2.0, accent) } else { Stroke::new(1.0, outline) };
            ui.painter().rect_stroke(rect, 4.0, stroke, StrokeKind::Inside);
            if r.on_hover_text(format!("#{hex:06X}")).clicked() {
                self.settings.set_paper(hex);
            }
        }
        let s = &mut self.settings;
        let byte = |v: f64| (v * 255.0).round() as u8;
        let mut rgb = [byte(s.paper_r), byte(s.paper_g), byte(s.paper_b)];
        if ui.color_edit_button_srgb(&mut rgb).on_hover_text("Any colour").changed() {
            let [r, g, b] = rgb.map(|c| c as f64 / 255.0);
            (s.paper_r, s.paper_g, s.paper_b) = (r, g, b);
        }
    }

    fn presets(&mut self, ui: &mut Ui) {
        let current = self.settings.current_preset().map(|p| p.name);
        match (&current, &self.settings.base_preset_name) {
            (Some(name), _) => ui.label(RichText::new(name).strong()),
            (None, Some(base)) => ui.label(RichText::new(format!("Modified from {base}")).strong()),
            (None, None) => ui.label(RichText::new("Custom").strong()),
        };
        ui.add_space(4.0);

        let built_in_count = crate::model::Preset::built_in().len();
        let mut delete = None;
        let mut commit_rename = None;
        for (i, p) in self.settings.all_presets().into_iter().enumerate() {
            if i == built_in_count {
                ui.separator();
                hint(ui, "Your presets");
            }
            let is_current = current.as_deref() == Some(p.name.as_str());
            ui.horizontal(|ui| {
                if let Some((old, typed)) = &mut self.renaming {
                    if *old == p.name {
                        let r = ui.add(egui::TextEdit::singleline(typed).desired_width(180.0));
                        let problem = self.settings.name_problem_renaming(typed, Some(old));
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if ui.add_enabled(problem.is_none(), egui::Button::new("Rename")).clicked()
                            || (enter && problem.is_none())
                        {
                            commit_rename = Some((old.clone(), typed.clone()));
                        }
                        if ui.button("Cancel").clicked() {
                            commit_rename = Some((String::new(), String::new()));
                        }
                        if let Some(why) = problem {
                            warn(ui, &why);
                        }
                        return;
                    }
                }
                let label = ui.selectable_label(is_current, &p.name);
                let label = match &p.note {
                    Some(n) => label.on_hover_text(n),
                    None => label,
                };
                if label.clicked() {
                    self.settings.apply(&p);
                }
                if i >= built_in_count {
                    if ui.small_button("Rename").clicked() {
                        self.renaming = Some((p.name.clone(), p.name.clone()));
                    }
                    if ui.small_button("Delete").clicked() {
                        delete = Some(p.name.clone());
                    }
                }
            });
        }
        if let Some((old, new)) = commit_rename {
            if !old.is_empty() {
                self.settings.rename_preset(&old, &new);
            }
            self.renaming = None;
        }
        if let Some(name) = delete {
            self.settings.delete_custom_preset(&name);
        }

        ui.add_space(6.0);
        match &mut self.new_name {
            Some(typed) => {
                let mut close = false;
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(typed).desired_width(180.0).hint_text("Name"));
                    let problem = self.settings.name_problem(typed);
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.add_enabled(problem.is_none(), egui::Button::new("Save")).clicked()
                        || (enter && problem.is_none())
                    {
                        self.settings.add_preset(typed);
                        close = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                    if let Some(why) = problem {
                        warn(ui, &why);
                    }
                });
                if close {
                    self.new_name = None;
                }
            }
            None => {
                ui.horizontal(|ui| {
                    if current.is_none() {
                        if let Some(base) = self.settings.base_preset_name.clone() {
                            if self.settings.is_custom(&base) && ui.button(format!("Update “{base}”")).clicked() {
                                self.settings.update_preset(&base);
                            }
                        }
                    }
                    if ui.button("Save as new…").clicked() {
                        let base = self.settings.base_preset_name.clone();
                        self.new_name = Some(self.settings.suggested_name(base.as_deref()));
                    }
                });
            }
        }
    }

    fn about(&mut self, ui: &mut Ui) {
        ui.add_space(10.0);
        let icon = self.icon.get_or_insert_with(|| {
            let image = match icon::rgba(256) {
                Some((rgba, w, h)) => egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba),
                None => egui::ColorImage::filled([1, 1], Color32::TRANSPARENT),
            };
            ui.ctx().load_texture("app-icon", image, egui::TextureOptions::LINEAR)
        });
        ui.horizontal(|ui| {
            ui.add(egui::Image::new((icon.id(), egui::vec2(64.0, 64.0))));
            ui.vertical(|ui| {
                ui.add_space(10.0);
                ui.heading("Paperink");
                hint(ui, &format!("Version {}", env!("CARGO_PKG_VERSION")));
            });
        });
        ui.add_space(8.0);
        ui.label("Makes the whole screen look like colour e-ink: muted colour, paper-white instead of \
                  glowing white, softer blacks and a faint paper grain.");
        ui.add_space(6.0);
        ui.label("It never captures the screen. Colour goes through the Windows Magnification colour \
                  effect, and grain is a click-through layer that screenshots and screen sharing don't see.");
        section(ui, "Settings file", |ui| {
            ui.label(RichText::new(self.path.display().to_string()).monospace().small());
            ui.horizontal(|ui| {
                if ui.button("Open file").clicked() {
                    self.host.open(&self.path);
                }
                if let Some(dir) = self.path.parent() {
                    if ui.button("Open folder").clicked() {
                        self.host.open(dir);
                    }
                }
            });
        });
    }
}
