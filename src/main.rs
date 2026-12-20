#![windows_subsystem = "windows"]
// egui UI. Skipped: tray icon, soundboard, per-voice hotkeys.
mod audio;
mod dsp;
mod system;
mod update;

use audio::{Engine, Shared};
use dsp::{GROUPS, PRESETS, Params};
use eframe::egui::{self, Color32, FontId, RichText, TextFormat, Widget, text::LayoutJob, vec2};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use update::Release;

const ACCENT: Color32 = Color32::from_rgb(139, 92, 246);
const ACCENT_DIM: Color32 = Color32::from_rgb(76, 52, 140);
const LIVE: Color32 = Color32::from_rgb(34, 197, 94);
const DANGER: Color32 = Color32::from_rgb(220, 38, 38);
const WARN: Color32 = Color32::from_rgb(248, 113, 113);
const BG: Color32 = Color32::from_rgb(15, 15, 21);
const PANEL: Color32 = Color32::from_rgb(22, 22, 31);
const CARD: Color32 = Color32::from_rgb(30, 30, 42);
const MUTED: Color32 = Color32::from_rgb(150, 150, 170);
const CABLE: &str = "CABLE Input";
const MINE: &str = "⭐ My voices";

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Saved {
    input: String,
    output: String,
    monitor_dev: String,
    monitor_on: bool,
    monitor_vol: f32,
    params: Params,
    preset: usize,
    gain: f32,
    volume: f32,
    gate_db: f32,
    auto_start: bool,
    custom: Vec<(String, Params)>,
    setup_done: bool,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            input: String::new(),
            output: String::new(),
            monitor_dev: String::new(),
            monitor_on: false,
            monitor_vol: 0.8,
            params: Params::default(),
            preset: 0,
            gain: 1.0,
            volume: 1.0,
            gate_db: -80.0,
            auto_start: false,
            custom: vec![],
            setup_done: false,
        }
    }
}

#[derive(Clone)]
enum Update {
    Checking,
    UpToDate,
    Failed(String),
    Available(Release),
    Installing,
}

#[derive(Clone, PartialEq)]
enum Cable {
    Idle,
    Installing,
    Finished(Result<(), String>),
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Voices,
    Tune,
    Setup,
}

struct App {
    shared: Arc<Mutex<Shared>>,
    level: Arc<AtomicU32>,
    error: Arc<Mutex<String>>,
    inputs: Vec<String>,
    outputs: Vec<String>,
    input: usize,
    output: usize,
    monitor_dev: usize,
    monitor_on: bool,
    engine: Option<Engine>,
    auto_start: bool,
    startup: bool,
    update: Arc<Mutex<Update>>,
    cable: Arc<Mutex<Cable>>,
    page: Page,
    tab: String,
    search: String,
    custom: Vec<(String, Params)>,
    new_name: String,
    setup_done: bool,
    hotkeys: Option<GlobalHotKeyManager>,
    meter: f32,
}

fn find(list: &[String], want: &str, fallback: &str) -> usize {
    list.iter().position(|n| n == want).or_else(|| list.iter().position(|n| n == fallback)).unwrap_or(0)
}

fn name_of(list: &[String], i: usize) -> String {
    list.get(i).cloned().unwrap_or_default()
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        style(&cc.egui_ctx);
        update::cleanup_old();
        let saved: Saved = cc.storage.and_then(|s| eframe::get_value(s, eframe::APP_KEY)).unwrap_or_default();
        let shared = Arc::new(Mutex::new(Shared {
            p: saved.params,
            preset: saved.preset.min(PRESETS.len() - 1),
            gain: saved.gain,
            volume: saved.volume,
            gate_db: saved.gate_db,
            bypass: false,
            monitor: saved.monitor_vol,
        }));
        let tab = PRESETS.iter().find(|x| x.2 == saved.params).map_or(GROUPS[0], |x| x.0).to_string();
        let mut app = Self {
            shared,
            level: Default::default(),
            error: Default::default(),
            inputs: vec![],
            outputs: vec![],
            input: 0,
            output: 0,
            monitor_dev: 0,
            monitor_on: saved.monitor_on,
            engine: None,
            auto_start: saved.auto_start,
            startup: system::startup_enabled(),
            update: Arc::new(Mutex::new(Update::Checking)),
            cable: Arc::new(Mutex::new(Cable::Idle)),
            page: if saved.setup_done { Page::Voices } else { Page::Setup },
            tab,
            search: String::new(),
            custom: saved.custom,
            new_name: String::new(),
            setup_done: saved.setup_done,
            hotkeys: None,
            meter: 0.0,
        };
        app.refresh(&saved.input, &saved.output, &saved.monitor_dev);
        app.hotkeys = hotkeys(app.shared.clone(), cc.egui_ctx.clone());

        let (state, ctx) = (app.update.clone(), cc.egui_ctx.clone());
        std::thread::spawn(move || {
            *state.lock().unwrap() = match update::check() {
                Ok(Some(r)) => Update::Available(r),
                Ok(None) => Update::UpToDate,
                Err(e) => Update::Failed(e),
            };
            ctx.request_repaint();
        });

        if app.auto_start {
            app.toggle();
        }
        app
    }

    /// Reload device lists, keeping chosen devices if still present, else system defaults.
    fn refresh(&mut self, input: &str, output: &str, monitor: &str) {
        self.inputs = audio::inputs();
        self.outputs = audio::outputs();
        let (di, d_o) = (audio::default_input(), audio::default_output());
        self.input = find(&self.inputs, input, &di);
        self.output = find(&self.outputs, output, &d_o);
        self.monitor_dev = find(&self.outputs, monitor, &d_o);
    }

    fn reload_devices(&mut self) {
        let (i, o, m) = (name_of(&self.inputs, self.input), name_of(&self.outputs, self.output), name_of(&self.outputs, self.monitor_dev));
        self.refresh(&i, &o, &m);
    }

    fn cable_index(&self) -> Option<usize> {
        self.outputs.iter().position(|n| n.contains(CABLE))
    }

    fn toggle(&mut self) {
        self.error.lock().unwrap().clear();
        if self.engine.take().is_none() {
            let monitor = self.monitor_on.then_some(self.monitor_dev);
            match audio::start(self.input, self.output, monitor, self.shared.clone(), self.level.clone(), self.error.clone()) {
                Ok(e) => self.engine = Some(e),
                Err(e) => *self.error.lock().unwrap() = e.to_string(),
            }
        }
        self.level.store(0, Ordering::Relaxed);
    }

    fn current_name(&self, p: &Params) -> String {
        PRESETS
            .iter()
            .find(|x| x.2 == *p)
            .map(|x| x.1.to_string())
            .or_else(|| self.custom.iter().find(|x| x.1 == *p).map(|x| format!("⭐ {}", x.0)))
            .unwrap_or_else(|| "🎛 Custom".into())
    }

    fn install_cable(&self, ctx: &egui::Context) {
        *self.cable.lock().unwrap() = Cable::Installing;
        let (state, ctx) = (self.cable.clone(), ctx.clone());
        std::thread::spawn(move || {
            *state.lock().unwrap() = Cable::Finished(system::install_cable());
            ctx.request_repaint();
        });
    }
}

/// Ctrl+Alt+V: effect on/off. Ctrl+Alt+Left/Right: previous/next voice. Work while the app is in the background.
fn hotkeys(shared: Arc<Mutex<Shared>>, ctx: egui::Context) -> Option<GlobalHotKeyManager> {
    let m = GlobalHotKeyManager::new().ok()?;
    let mods = Some(Modifiers::CONTROL | Modifiers::ALT);
    let [toggle, prev, next] = [Code::KeyV, Code::ArrowLeft, Code::ArrowRight].map(|c| HotKey::new(mods, c));
    for k in [toggle, prev, next] {
        let _ = m.register(k);
    }
    GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
        if e.state != HotKeyState::Pressed {
            return;
        }
        let mut s = shared.lock().unwrap();
        let n = PRESETS.len();
        if e.id == toggle.id() {
            s.bypass = !s.bypass;
        } else if e.id == next.id() || e.id == prev.id() {
            s.preset = if e.id == next.id() { (s.preset + 1) % n } else { (s.preset + n - 1) % n };
            s.p = PRESETS[s.preset].2;
            s.bypass = false;
        }
        ctx.request_repaint();
    }));
    Some(m)
}

fn style(ctx: &egui::Context) {
    ctx.set_visuals(egui::Visuals::dark());
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.slider_width = 180.0;
        s.spacing.interact_size.y = 26.0;
        let v = &mut s.visuals;
        v.selection.bg_fill = ACCENT;
        v.hyperlink_color = Color32::from_rgb(167, 139, 250);
        v.panel_fill = BG;
        v.window_fill = PANEL;
        v.extreme_bg_color = Color32::from_rgb(12, 12, 17);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
            w.corner_radius = 8.into();
        }
        v.widgets.inactive.weak_bg_fill = Color32::from_rgb(38, 38, 54);
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(52, 50, 76);
        v.widgets.active.weak_bg_fill = ACCENT_DIM;
        for (t, f) in s.text_styles.iter_mut() {
            f.size = match t {
                egui::TextStyle::Heading => 22.0,
                egui::TextStyle::Small => 12.0,
                _ => 15.0,
            };
        }
    });
}

fn card<R>(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let r = egui::Frame::new()
        .fill(CARD)
        .corner_radius(12)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() {
                ui.label(RichText::new(title).strong().size(16.0));
                ui.add_space(2.0);
            }
            body(ui)
        })
        .inner;
    ui.add_space(4.0);
    r
}

/// Big emoji over the name.
fn voice_button(ui: &mut egui::Ui, label: &str, selected: bool, w: f32) -> egui::Response {
    let (emoji, name) = label.split_once(' ').unwrap_or(("🎛", label));
    let color = if selected { Color32::WHITE } else { ui.visuals().text_color() };
    let mut job = LayoutJob::default();
    job.halign = egui::Align::Center;
    job.append(emoji, 0.0, TextFormat { font_id: FontId::proportional(26.0), color, ..Default::default() });
    job.append(&format!("\n{name}"), 0.0, TextFormat { font_id: FontId::proportional(14.0), color, ..Default::default() });
    let b = egui::Button::new(job).corner_radius(12).fill(if selected { ACCENT } else { CARD });
    ui.add_sized([w, 78.0], b)
}

/// Slider sized to leave room for its value box and label in narrow columns.
fn fit(ui: &mut egui::Ui) {
    ui.spacing_mut().slider_width = (ui.available_width() - 170.0).clamp(60.0, 260.0);
}

fn slider(ui: &mut egui::Ui, v: &mut f32, range: std::ops::RangeInclusive<f32>, text: &str, hint: &str) {
    fit(ui);
    let r = egui::Slider::new(v, range).text(text).ui(ui);
    if !hint.is_empty() {
        r.on_hover_text(hint);
    }
}

fn log_slider(ui: &mut egui::Ui, v: &mut f32, range: std::ops::RangeInclusive<f32>, text: &str) {
    fit(ui);
    egui::Slider::new(v, range).logarithmic(true).text(text).ui(ui);
}

fn note(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).small().color(MUTED));
}

impl App {
    fn sidebar(&mut self, ui: &mut egui::Ui, s: &mut Shared, live: bool) {
        ui.add_space(6.0);
        ui.label(RichText::new("🎙 Voice Changer").size(20.0).strong());
        ui.add_space(8.0);

        let (text, fill) = if live { ("■  Stop", DANGER) } else { ("▶  Start", ACCENT) };
        let btn = egui::Button::new(RichText::new(text).size(18.0).strong().color(Color32::WHITE)).fill(fill).corner_radius(12);
        if ui.add_sized([ui.available_width(), 48.0], btn).clicked() {
            self.toggle();
        }

        let peak = f32::from_bits(self.level.load(Ordering::Relaxed));
        self.meter = peak.sqrt().min(1.0).max(self.meter * 0.85);
        ui.add(egui::ProgressBar::new(if live { self.meter } else { 0.0 }).desired_height(6.0).fill(LIVE));

        if live {
            ui.label(RichText::new("● LIVE").color(LIVE).strong());
        } else {
            ui.label(RichText::new("○ Off").color(MUTED));
        }
        ui.label(RichText::new(self.current_name(&s.p)).size(17.0).strong());

        let (t, c) = if s.bypass { ("🔇 Effect OFF", DANGER) } else { ("🎭 Effect ON", ACCENT_DIM) };
        if ui.add_sized([ui.available_width(), 30.0], egui::Button::new(t).fill(c)).on_hover_text("Ctrl+Alt+V").clicked() {
            s.bypass = !s.bypass;
        }
        let e = self.error.lock().unwrap().clone();
        if !e.is_empty() {
            ui.colored_label(WARN, format!("⚠ {e}"));
        }

        ui.add_space(10.0);
        for (page, label) in [(Page::Voices, "🎭  Voices"), (Page::Tune, "🎚  Fine tune"), (Page::Setup, "⚙  Setup")] {
            let b = egui::Button::new(RichText::new(label).size(16.0)).selected(self.page == page).frame_when_inactive(false);
            if ui.add_sized([ui.available_width(), 34.0], b).clicked() {
                self.page = page;
            }
        }

        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            let status = match &*self.update.lock().unwrap() {
                Update::Checking => "checking for updates…".into(),
                Update::UpToDate => "up to date".into(),
                Update::Failed(e) => e.clone(),
                Update::Available(r) => format!("v{} available", r.version),
                Update::Installing => "updating…".into(),
            };
            note(ui, &format!("v{} · {status}", env!("CARGO_PKG_VERSION")));
            if self.hotkeys.is_some() {
                note(ui, "Ctrl+Alt+V  effect on/off\nCtrl+Alt+← →  change voice");
            }
        });
    }

    fn update_banner(&mut self, ui: &mut egui::Ui) {
        let Update::Available(r) = self.update.lock().unwrap().clone() else { return };
        egui::Frame::new().fill(ACCENT).corner_radius(10).inner_margin(10).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("✨ Version {} is available", r.version)).color(Color32::WHITE).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Update now").clicked() {
                        self.engine = None;
                        *self.update.lock().unwrap() = Update::Installing;
                        let (state, ctx) = (self.update.clone(), ui.ctx().clone());
                        std::thread::spawn(move || match update::install(&r) {
                            Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                            Err(e) => {
                                *state.lock().unwrap() = Update::Failed(format!("update failed: {e}"));
                                ctx.request_repaint();
                            }
                        });
                    }
                });
            });
        });
        ui.add_space(6.0);
    }

    fn voices_page(&mut self, ui: &mut egui::Ui, s: &mut Shared) {
        ui.horizontal_wrapped(|ui| {
            for g in GROUPS.iter().copied().chain([MINE]) {
                let on = self.tab == g && self.search.is_empty();
                let b = egui::Button::new(RichText::new(g).strong().color(if on { Color32::WHITE } else { MUTED }))
                    .fill(if on { ACCENT } else { CARD })
                    .corner_radius(16);
                if ui.add(b).clicked() {
                    self.tab = g.into();
                    self.search.clear();
                }
            }
        });
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("🔍 Search all voices…").desired_width(f32::INFINITY));
        ui.add_space(4.0);

        let q = self.search.to_lowercase();
        let mine = |c: &[(String, Params)], q: &str| -> Vec<(String, Params, Option<usize>)> {
            c.iter().filter(|x| x.0.to_lowercase().contains(q)).map(|(n, p)| (format!("⭐ {n}"), *p, None)).collect()
        };
        let items: Vec<(String, Params, Option<usize>)> = if q.is_empty() && self.tab == MINE {
            mine(&self.custom, "")
        } else {
            let mut v: Vec<_> = PRESETS
                .iter()
                .enumerate()
                .filter(|(_, x)| if q.is_empty() { x.0 == self.tab } else { x.1.to_lowercase().contains(&q) })
                .map(|(i, x)| (x.1.to_string(), x.2, Some(i)))
                .collect();
            if !q.is_empty() {
                v.extend(mine(&self.custom, &q));
            }
            v
        };
        if items.is_empty() {
            ui.add_space(20.0);
            ui.label(RichText::new(if self.tab == MINE && q.is_empty() {
                "No saved voices yet. Tweak a voice in 🎚 Fine tune and press 💾 Save."
            } else {
                "No voices match."
            }).color(MUTED));
            return;
        }

        let mut delete = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            let gap = 10.0;
            let cols = ((ui.available_width() + gap) / (118.0 + gap)).floor().max(1.0) as usize;
            let w = (ui.available_width() - gap * (cols - 1) as f32) / cols as f32;
            egui::Grid::new("voices").spacing([gap, gap]).show(ui, |ui| {
                for (n, (label, p, preset)) in items.iter().enumerate() {
                    let r = voice_button(ui, label, s.p == *p && !s.bypass, w);
                    if r.clicked() {
                        s.p = *p;
                        s.bypass = false;
                        if let Some(i) = preset {
                            s.preset = *i;
                        }
                    }
                    if preset.is_none() {
                        r.context_menu(|ui| {
                            if ui.button("🗑 Delete").clicked() {
                                delete = Some(label.trim_start_matches("⭐ ").to_string());
                            }
                        });
                    }
                    if n % cols == cols - 1 {
                        ui.end_row();
                    }
                }
            });
            if self.tab == MINE && q.is_empty() {
                note(ui, "Right-click a saved voice to delete it.");
            }
        });
        if let Some(d) = delete {
            self.custom.retain(|x| x.0 != d);
        }
    }

    fn tune_page(&mut self, ui: &mut egui::Ui, s: &mut Shared) {
        ui.heading(format!("Fine tune: {}", self.current_name(&s.p)));
        ui.add_space(4.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            let p = &mut s.p;
            ui.columns(2, |c| {
                card(&mut c[0], "🗣 Voice", |ui| {
                    slider(ui, &mut p.pitch, 0.5..=2.0, "Pitch", "How high or low you sound.");
                    slider(ui, &mut p.formant, 0.5..=1.8, "Voice size", "Throat size. Below 1 = bigger/deeper, above 1 = smaller. Move it with pitch for a realistic gender change.");
                    slider(ui, &mut p.wobble, 0.0..=0.1, "Wobble", "Shaky pitch, like an old or scared voice.");
                });
                card(&mut c[0], "🎨 Tone", |ui| {
                    log_slider(ui, &mut p.tone_hz, 80.0..=6000.0, "Tone Hz");
                    slider(ui, &mut p.tone_db, -12.0..=12.0, "Tone boost dB", "Boost or cut around Tone Hz. ~1500 Hz boost = nasal.");
                    log_slider(ui, &mut p.lowcut, 20.0..=1500.0, "Low cut Hz");
                    log_slider(ui, &mut p.highcut, 1000.0..=20000.0, "High cut Hz");
                });
                card(&mut c[1], "✨ Effects", |ui| {
                    slider(ui, &mut p.robot, 0.0..=1.0, "Robot", "");
                    slider(ui, &mut p.robot_hz, 10.0..=200.0, "Robot speed", "");
                    slider(ui, &mut p.drive, 0.0..=100.0, "Distortion", "");
                    slider(ui, &mut p.chorus, 0.0..=1.0, "Chorus", "Sounds like several voices at once.");
                    slider(ui, &mut p.echo, 0.0..=0.8, "Echo", "");
                    slider(ui, &mut p.reverb, 0.0..=1.0, "Reverb", "Room sound.");
                    slider(ui, &mut p.room, 0.0..=1.0, "Room size", "");
                });
                card(&mut c[1], "📉 Bad mic", |ui| {
                    slider(ui, &mut p.hold, 1.0..=16.0, "Low sample rate", "");
                    slider(ui, &mut p.bits, 0.0..=12.0, "Bit crush", "0 = off. Fewer bits = crunchier.");
                    slider(ui, &mut p.noise, 0.0..=0.05, "Hiss", "");
                    slider(ui, &mut p.dropout, 0.0..=1.0, "Dropouts", "Random cut-outs like a bad connection.");
                });
            });
            card(ui, "", |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.new_name).hint_text("Name your voice").desired_width(200.0));
                    let name = self.new_name.trim().to_string();
                    if ui.add_enabled(!name.is_empty(), egui::Button::new("💾 Save to My voices").fill(ACCENT)).clicked() {
                        self.custom.retain(|x| x.0 != name);
                        self.custom.push((name, s.p));
                        self.new_name.clear();
                        self.tab = MINE.into();
                    }
                    if ui.button("↺ Reset to Normal").clicked() {
                        s.p = Params::default();
                    }
                });
            });
        });
    }

    fn device_combo(ui: &mut egui::Ui, id: &str, selected: &mut usize, list: &[String]) {
        egui::ComboBox::from_id_salt(id)
            .width(ui.available_width() - 50.0)
            .truncate()
            .show_index(ui, selected, list.len(), |i| list[i].clone());
    }

    fn setup_page(&mut self, ui: &mut egui::Ui, s: &mut Shared, live: bool) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            if !self.setup_done {
                ui.heading("👋 Welcome! Three quick steps:");
                ui.add_space(4.0);
            }
            card(ui, "1  🎤 Your microphone", |ui| {
                ui.add_enabled_ui(!live, |ui| Self::device_combo(ui, "in", &mut self.input, &self.inputs));
                slider(ui, &mut s.gain, 0.0..=4.0, "Mic boost", "Raise if your voice is quiet.");
                slider(ui, &mut s.gate_db, -80.0..=-20.0, "Noise gate dB", "Mutes background noise between words. -80 = off. Raise until the hiss disappears.");
            });

            card(ui, "2  🎮 Where should your new voice go?", |ui| {
                ui.add_enabled_ui(!live, |ui| {
                    ui.horizontal(|ui| {
                        Self::device_combo(ui, "out", &mut self.output, &self.outputs);
                        if ui.button("↻").on_hover_text("Reload devices").clicked() {
                            self.reload_devices();
                        }
                    });
                });
                slider(ui, &mut s.volume, 0.0..=2.0, "Output volume", "");

                let cable = self.cable.lock().unwrap().clone();
                match (self.cable_index(), &cable) {
                    (_, Cable::Installing) => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Installing virtual cable… click Yes on the Windows prompt.");
                        });
                    }
                    (Some(i), _) if i != self.output => {
                        if ui.add_enabled(!live, egui::Button::new(RichText::new("🎮 Send my voice to Discord / games").strong()).fill(ACCENT)).clicked() {
                            self.output = i;
                            self.monitor_on = true;
                        }
                        note(ui, "Virtual cable found. Click above, then pick \"CABLE Output\" as your mic in Discord or your game.");
                    }
                    (Some(_), _) => {
                        ui.label(RichText::new("✔ Sending to the virtual cable.").color(LIVE));
                        ui.label(RichText::new("In Discord / your game: Settings → Voice → Input device → \"CABLE Output\".").small());
                    }
                    (None, Cable::Finished(Ok(()))) => {
                        ui.label(RichText::new("✔ Virtual cable installed. Press ↻. If it doesn't show up, restart your PC.").color(LIVE));
                    }
                    (None, _) => {
                        if let Cable::Finished(Err(e)) = &cable {
                            ui.colored_label(WARN, format!("⚠ {e}"));
                        }
                        if ui.add(egui::Button::new(RichText::new("⬇ Install virtual cable (one click)").strong()).fill(ACCENT)).clicked() {
                            self.install_cable(ui.ctx());
                        }
                        ui.horizontal_wrapped(|ui| {
                            note(ui, "Needed to use your voice in Discord/games. Downloads the free");
                            ui.hyperlink_to(RichText::new("VB-Audio Virtual Cable").small(), "https://vb-audio.com/Cable/");
                            note(ui, "from its maker (donationware; installing means you accept its license).");
                        });
                    }
                }
            });
            if *self.cable.lock().unwrap() == Cable::Finished(Ok(())) && self.cable_index().is_none() && ui.ctx().cumulative_frame_nr() % 60 == 0 {
                self.reload_devices(); // driver can take a few seconds to appear
            }

            card(ui, "3  🎧 Hear yourself", |ui| {
                ui.add_enabled_ui(!live, |ui| {
                    ui.checkbox(&mut self.monitor_on, "Also play my voice in my headphones");
                    if self.monitor_on {
                        Self::device_combo(ui, "mon", &mut self.monitor_dev, &self.outputs);
                    }
                });
                if self.monitor_on {
                    slider(ui, &mut s.monitor, 0.0..=1.5, "Headphone volume", "");
                }
            });
            if live {
                note(ui, "Stop to change devices.");
            }

            card(ui, "⚙ App", |ui| {
                ui.checkbox(&mut self.auto_start, "Turn voice on when the app opens");
                if ui.checkbox(&mut self.startup, "Open with Windows").changed() {
                    system::set_startup(self.startup);
                }
                if self.hotkeys.is_some() {
                    note(ui, "Hotkeys (work in games too): Ctrl+Alt+V effect on/off · Ctrl+Alt+← / → previous / next voice");
                }
                note(ui, "Tip: use headphones so speakers don't feed back into the mic.");
            });

            if !self.setup_done {
                let b = egui::Button::new(RichText::new("✔ Done, pick a voice").strong().color(Color32::WHITE)).fill(LIVE);
                if ui.add_sized([ui.available_width(), 40.0], b).clicked() {
                    self.setup_done = true;
                    self.page = Page::Voices;
                    if self.engine.is_none() {
                        self.toggle();
                    }
                }
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let live = self.engine.is_some();
        if live {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        }
        // Edit a copy so the audio thread never waits on the UI.
        let orig = *self.shared.lock().unwrap();
        let mut s = orig;

        egui::Panel::left("side")
            .exact_size(220.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(PANEL).inner_margin(14))
            .show(ui, |ui| self.sidebar(ui, &mut s, live));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(16))
            .show(ui, |ui| {
                self.update_banner(ui);
                match self.page {
                    Page::Voices => self.voices_page(ui, &mut s),
                    Page::Tune => self.tune_page(ui, &mut s),
                    Page::Setup => self.setup_page(ui, &mut s, live),
                }
            });

        // Only write back if the UI changed something, so hotkey changes made meanwhile survive.
        if s != orig {
            *self.shared.lock().unwrap() = s;
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let s = *self.shared.lock().unwrap();
        let saved = Saved {
            input: name_of(&self.inputs, self.input),
            output: name_of(&self.outputs, self.output),
            monitor_dev: name_of(&self.outputs, self.monitor_dev),
            monitor_on: self.monitor_on,
            monitor_vol: s.monitor,
            params: s.p,
            preset: s.preset,
            gain: s.gain,
            volume: s.volume,
            gate_db: s.gate_db,
            auto_start: self.auto_start,
            custom: self.custom.clone(),
            setup_done: self.setup_done,
        };
        eframe::set_value(storage, eframe::APP_KEY, &saved);
    }
}

fn main() -> eframe::Result {
    // The installer runs `voice.exe --install-cable` when the user ticks that box.
    if std::env::args().any(|a| a == "--install-cable") {
        std::process::exit(if system::install_cable().is_ok() { 0 } else { 1 });
    }
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Voice Changer")
            .with_inner_size([900.0, 640.0])
            .with_min_inner_size([720.0, 520.0]),
        ..Default::default()
    };
    let r = eframe::run_native("Voice Changer", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))));
    update::relaunch_if_updated();
    r
}
