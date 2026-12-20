#![windows_subsystem = "windows"]
// egui UI. Skipped: tray icon, soundboard, AI voice models.
mod audio;
mod dsp;
mod health;
mod system;
mod update;

use audio::{Engine, Links, Shared, Stats};
use dsp::{GROUPS, MIC_PRESETS, Mic, PRESETS, Params};
use eframe::egui::{self, Color32, FontId, RichText, TextFormat, Widget, text::LayoutJob, vec2};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use health::{Facts, Fix, Problem};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use update::Release;

const ACCENT: Color32 = Color32::from_rgb(139, 92, 246);
const ACCENT_DIM: Color32 = Color32::from_rgb(76, 52, 140);
const LIVE: Color32 = Color32::from_rgb(34, 197, 94);
const AMBER: Color32 = Color32::from_rgb(245, 158, 11);
const DANGER: Color32 = Color32::from_rgb(220, 38, 38);
const WARN: Color32 = Color32::from_rgb(248, 113, 113);
const BG: Color32 = Color32::from_rgb(15, 15, 21);
const PANEL: Color32 = Color32::from_rgb(22, 22, 31);
const CARD: Color32 = Color32::from_rgb(30, 30, 42);
const MUTED: Color32 = Color32::from_rgb(150, 150, 170);
const MINE: &str = "⭐ My voices";
const AUTOTUNE_SECS: f32 = 5.0;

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
    mic: Mic,
    volume: f32,
    auto_start: bool,
    preview: bool,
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
            mic: Mic::default(),
            volume: 1.0,
            auto_start: false,
            preview: true,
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
    Mic,
    Lab,
    Setup,
}

struct App {
    links: Links,
    inputs: Vec<String>,
    outputs: Vec<String>,
    input: usize,
    output: usize,
    monitor_dev: usize,
    monitor_on: bool,
    engine: Option<Engine>,
    live_since: Instant,
    player: Option<cpal::Stream>,
    auto_start: bool,
    startup: bool,
    preview: bool,
    update: Arc<Mutex<Update>>,
    cable: Arc<Mutex<Cable>>,
    page: Page,
    tab: String,
    search: String,
    custom: Vec<(String, Params)>,
    new_name: String,
    import: String,
    setup_done: bool,
    hotkeys: Option<GlobalHotKeyManager>,
    meter: f32,
    autotune: Option<Instant>,
    autotune_msg: String,
    toast: Option<(String, Instant)>,
}

/// Index of a saved device name, or 0 ("System default") if it's gone.
fn find(list: &[String], want: &str) -> usize {
    list.iter().position(|n| n == want).unwrap_or(0)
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
            mic: saved.mic,
            volume: saved.volume,
            bypass: false,
            monitor: saved.monitor_vol,
            favs: [None; 9],
        }));
        let tab = PRESETS.iter().find(|x| x.2 == saved.params).map_or(GROUPS[0], |x| x.0).to_string();
        let mut app = Self {
            links: Links {
                shared,
                level: Arc::new(AtomicU32::new(0)),
                stats: Default::default(),
                lab: Default::default(),
                error: Default::default(),
            },
            inputs: vec![],
            outputs: vec![],
            input: 0,
            output: 0,
            monitor_dev: 0,
            monitor_on: saved.monitor_on,
            engine: None,
            live_since: Instant::now(),
            player: None,
            auto_start: saved.auto_start,
            startup: system::startup_enabled(),
            preview: saved.preview,
            update: Arc::new(Mutex::new(Update::Checking)),
            cable: Arc::new(Mutex::new(Cable::Idle)),
            page: if saved.setup_done { Page::Voices } else { Page::Setup },
            tab,
            search: String::new(),
            custom: saved.custom,
            new_name: String::new(),
            import: String::new(),
            setup_done: saved.setup_done,
            hotkeys: None,
            meter: 0.0,
            autotune: None,
            autotune_msg: String::new(),
            toast: None,
        };
        app.refresh(&saved.input, &saved.output, &saved.monitor_dev);
        app.hotkeys = hotkeys(app.links.shared.clone(), cc.egui_ctx.clone());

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
        self.input = find(&self.inputs, input);
        self.output = find(&self.outputs, output);
        self.monitor_dev = find(&self.outputs, monitor);
    }

    fn reload_devices(&mut self) {
        let (i, o, m) = (name_of(&self.inputs, self.input), name_of(&self.outputs, self.output), name_of(&self.outputs, self.monitor_dev));
        self.refresh(&i, &o, &m);
    }

    fn cable_index(&self) -> Option<usize> {
        // prefer the stereo endpoint over "CABLE In 16 Ch"
        let pos = |f: fn(&str) -> bool| self.outputs.iter().position(|n| f(n));
        pos(|n| health::is_cable(n) && !n.to_lowercase().contains("16 ch")).or_else(|| pos(health::is_cable))
    }

    fn toggle(&mut self) {
        self.links.error.lock().unwrap().clear();
        if self.engine.take().is_none() {
            let (input, output) = (name_of(&self.inputs, self.input), name_of(&self.outputs, self.output));
            let monitor = self.monitor_on.then(|| name_of(&self.outputs, self.monitor_dev));
            match audio::start(&input, &output, monitor.as_deref(), &self.links) {
                Ok(e) => {
                    self.engine = Some(e);
                    self.live_since = Instant::now();
                }
                Err(e) => *self.links.error.lock().unwrap() = e.to_string(),
            }
        }
        self.links.lab.lock().unwrap().recording = false;
        self.links.level.store(0, Ordering::Relaxed);
    }

    fn restart(&mut self) {
        self.engine = None;
        self.toggle();
    }

    fn ensure_live(&mut self) {
        if self.engine.is_none() {
            self.toggle();
        }
    }

    fn say(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn current_name(&self, p: &Params) -> String {
        PRESETS
            .iter()
            .find(|x| x.2 == *p)
            .map(|x| x.1.to_string())
            .or_else(|| self.custom.iter().find(|x| x.1 == *p).map(|x| format!("⭐ {}", x.0)))
            .unwrap_or_else(|| "🎛 Custom".into())
    }

    fn save_voice(&mut self, name: String, p: Params) {
        self.custom.retain(|x| x.0 != name);
        self.custom.push((name.clone(), p));
        self.say(format!("Saved \"{name}\" to My voices"));
    }

    fn install_cable(&self, ctx: &egui::Context) {
        *self.cable.lock().unwrap() = Cable::Installing;
        let (state, ctx) = (self.cable.clone(), ctx.clone());
        std::thread::spawn(move || {
            *state.lock().unwrap() = Cable::Finished(system::install_cable());
            ctx.request_repaint();
        });
    }

    /// Plays the test clip (optionally through a voice) on headphones if "hear yourself" is set, else the Windows default.
    fn play_clip(&mut self, voice: Option<&Params>) {
        let (clip, sr) = {
            let lab = self.links.lab.lock().unwrap();
            (lab.clip.clone(), lab.sr)
        };
        if clip.is_empty() {
            return;
        }
        let samples = match voice {
            Some(p) => audio::render(&clip, sr, p),
            None => clip,
        };
        let device = if self.monitor_on { name_of(&self.outputs, self.monitor_dev) } else { audio::SYSTEM_DEFAULT.into() };
        match audio::play(&device, samples, sr) {
            Ok(s) => self.player = Some(s),
            Err(e) => self.say(format!("Can't play: {e}")),
        }
    }

    fn start_autotune(&mut self) {
        self.ensure_live();
        let mut st = self.links.stats.lock().unwrap();
        st.min_raw_db = 0.0;
        st.max_raw_db = -100.0;
        drop(st);
        self.autotune = Some(Instant::now());
        self.autotune_msg.clear();
        self.page = Page::Mic;
    }

    /// After 5 s of talking: boost so speech sits near -20 dB, gate just above the room noise.
    fn finish_autotune(&mut self, s: &mut Shared) {
        let st = *self.links.stats.lock().unwrap();
        self.autotune = None;
        if st.max_raw_db < -60.0 {
            self.autotune_msg = "Didn't hear you. Check your mic in Setup, then try again.".into();
            return;
        }
        let gain = 10f32.powf((-20.0 - st.max_raw_db) / 20.0).clamp(0.25, 8.0);
        let g = 20.0 * gain.log10();
        let noise = st.min_raw_db + g;
        let gate = if noise < -65.0 { -80.0 } else { (noise + 8.0).min(st.max_raw_db + g - 15.0).clamp(-80.0, -30.0) };
        s.mic.gain = gain;
        s.mic.gate_db = gate;
        self.autotune_msg = format!(
            "✔ Done: mic boost ×{gain:.1}, noise gate {}.",
            if gate <= -80.0 { "off (your room is quiet)".to_string() } else { format!("{gate:.0} dB") }
        );
    }

    fn facts(&self, s: &Shared) -> Facts {
        let st: Stats = *self.links.stats.lock().unwrap();
        Facts {
            live: self.engine.is_some(),
            secs_live: self.live_since.elapsed().as_secs_f32(),
            stalled: st.last.is_some_and(|t| t.elapsed() > Duration::from_millis(1500)),
            recent_db: st.recent_db,
            floor_db: st.floor_db,
            clips: st.clips,
            gate_on: s.mic.gate_db > -80.0,
            error: self.links.error.lock().unwrap().clone(),
            output: name_of(&self.outputs, self.output),
            monitor: self.monitor_on.then(|| name_of(&self.outputs, self.monitor_dev)),
            cable_installed: self.cable_index().is_some(),
        }
    }

    fn apply_fix(&mut self, fix: Fix, s: &mut Shared, ctx: &egui::Context) {
        match fix {
            Fix::Restart => self.restart(),
            Fix::AutoTune => self.start_autotune(),
            Fix::LowerGain => s.mic.gain = (s.mic.gain * 0.6).max(0.1),
            Fix::OpenPrivacy => system::open("ms-settings:privacy-microphone"),
            Fix::EnableMonitor => {
                self.monitor_on = true;
                if self.engine.is_some() {
                    self.restart();
                }
            }
            Fix::InstallCable => {
                self.page = Page::Setup;
                if *self.cable.lock().unwrap() != Cable::Installing {
                    self.install_cable(ctx);
                }
            }
        }
    }
}

/// Ctrl+Alt+V effect on/off, Ctrl+Alt+Left/Right previous/next voice, Ctrl+Alt+1..9 My voices.
/// Handled on the message thread, so they work while a game has focus.
fn hotkeys(shared: Arc<Mutex<Shared>>, ctx: egui::Context) -> Option<GlobalHotKeyManager> {
    let m = GlobalHotKeyManager::new().ok()?;
    let mods = Some(Modifiers::CONTROL | Modifiers::ALT);
    let [toggle, prev, next] = [Code::KeyV, Code::ArrowLeft, Code::ArrowRight].map(|c| HotKey::new(mods, c));
    let digits = [Code::Digit1, Code::Digit2, Code::Digit3, Code::Digit4, Code::Digit5, Code::Digit6, Code::Digit7, Code::Digit8, Code::Digit9]
        .map(|c| HotKey::new(mods, c));
    for k in [toggle, prev, next].iter().chain(&digits) {
        let _ = m.register(*k);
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
        } else if let Some(i) = digits.iter().position(|d| d.id() == e.id) {
            if let Some(p) = s.favs[i] {
                s.p = p;
                s.bypass = false;
            }
        }
        ctx.request_repaint();
    }));
    Some(m)
}

fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark); // ignore Windows light mode: the colors below are for dark only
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

fn button(text: &str, fill: Color32) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_string()).strong().color(Color32::WHITE)).fill(fill)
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

/// dB level bar: green when speech sits in the sweet spot.
fn level_meter(ui: &mut egui::Ui, db: f32, live: bool) {
    let frac = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
    let color = if !live { CARD } else if db > -6.0 { DANGER } else if db > -30.0 { LIVE } else { AMBER };
    let text = if !live { "Start the voice to see your level".into() } else { format!("{db:.0} dB") };
    ui.add(egui::ProgressBar::new(if live { frac } else { 0.0 }).fill(color).text(text).desired_height(18.0));
}

impl App {
    fn sidebar(&mut self, ui: &mut egui::Ui, s: &mut Shared, live: bool, problems: &[Problem]) {
        ui.add_space(6.0);
        ui.label(RichText::new("🎙 Voice Changer").size(20.0).strong());
        ui.add_space(8.0);

        let (text, fill) = if live { ("■  Stop", DANGER) } else { ("▶  Start", ACCENT) };
        let btn = egui::Button::new(RichText::new(text).size(18.0).strong().color(Color32::WHITE)).fill(fill).corner_radius(12);
        if ui.add_sized([ui.available_width(), 48.0], btn).clicked() {
            self.toggle();
        }

        let peak = f32::from_bits(self.links.level.load(Ordering::Relaxed));
        self.meter = peak.sqrt().min(1.0).max(self.meter * 0.85);
        ui.add(egui::ProgressBar::new(if live { self.meter } else { 0.0 }).desired_height(6.0).fill(LIVE));

        ui.horizontal(|ui| {
            if live {
                ui.label(RichText::new("● LIVE").color(LIVE).strong());
            } else {
                ui.label(RichText::new("○ Off").color(MUTED));
            }
            let warns = problems.iter().filter(|p| p.warn).count();
            if warns > 0 && ui.add(egui::Button::new(RichText::new(format!("⚠ {warns}")).color(WARN)).frame_when_inactive(false)).on_hover_text("Problems found: see Setup").clicked() {
                self.page = Page::Setup;
            }
        });
        ui.label(RichText::new(self.current_name(&s.p)).size(17.0).strong());

        let (t, c) = if s.bypass { ("🔇 Effect OFF", DANGER) } else { ("🎭 Effect ON", ACCENT_DIM) };
        if ui.add_sized([ui.available_width(), 30.0], egui::Button::new(t).fill(c)).on_hover_text("Ctrl+Alt+V").clicked() {
            s.bypass = !s.bypass;
        }
        ui.spacing_mut().slider_width = ui.available_width() - 60.0;
        egui::Slider::new(&mut s.p.mix, 0.0..=1.0).show_value(false).text("Strength").ui(ui).on_hover_text("Blend between your normal voice and the effect.");
        ui.horizontal(|ui| {
            if ui.button("🎲 Random").on_hover_text("Pick a random voice").clicked() {
                let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
                let i = nanos as usize % PRESETS.len();
                s.p = PRESETS[i].2;
                s.preset = i;
                s.bypass = false;
            }
            if ui.button("💾 Save").on_hover_text("Save this voice to My voices").clicked() {
                let name = format!("My voice {}", self.custom.len() + 1);
                self.save_voice(name, s.p);
            }
        });

        ui.add_space(8.0);
        for (page, label) in [
            (Page::Voices, "🎭  Voices"),
            (Page::Tune, "🎚  Fine tune"),
            (Page::Mic, "🎤  My mic"),
            (Page::Lab, "🎧  Test & record"),
            (Page::Setup, "⚙  Setup"),
        ] {
            let b = egui::Button::new(RichText::new(label).size(16.0)).selected(self.page == page).frame_when_inactive(false);
            if ui.add_sized([ui.available_width(), 32.0], b).clicked() {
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
            if let Some((msg, at)) = &self.toast {
                if at.elapsed() < Duration::from_secs(4) {
                    ui.label(RichText::new(msg).small().color(LIVE));
                    ui.ctx().request_repaint_after(Duration::from_millis(500));
                }
            }
        });
    }

    fn banners(&mut self, ui: &mut egui::Ui, s: &mut Shared, problems: &[Problem]) {
        if let Update::Available(r) = self.update.lock().unwrap().clone() {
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
        if self.page != Page::Setup {
            if let Some(p) = problems.iter().find(|p| p.warn) {
                self.problem_row(ui, s, p);
                ui.add_space(4.0);
            }
        }
    }

    fn problem_row(&mut self, ui: &mut egui::Ui, s: &mut Shared, p: &Problem) {
        let (fill, icon) = if p.warn { (Color32::from_rgb(60, 24, 28), "⚠") } else { (Color32::from_rgb(28, 34, 52), "💡") };
        egui::Frame::new().fill(fill).corner_radius(10).inner_margin(10).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("{icon} {}", p.text)).color(if p.warn { WARN } else { Color32::LIGHT_GRAY }));
                if let Some(fix) = p.fix {
                    let label = match fix {
                        Fix::Restart => "↻ Restart audio",
                        Fix::AutoTune => "✨ Auto-tune mic",
                        Fix::LowerGain => "🔉 Lower boost",
                        Fix::OpenPrivacy => "🔒 Open mic privacy",
                        Fix::EnableMonitor => "🎧 Hear myself",
                        Fix::InstallCable => "⬇ Install cable",
                    };
                    if ui.button(label).clicked() {
                        self.apply_fix(fix, s, ui.ctx());
                    }
                }
            });
        });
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
        ui.horizontal(|ui| {
            let has_clip = !self.links.lab.lock().unwrap().clip.is_empty();
            ui.add_enabled(has_clip, egui::Checkbox::new(&mut self.preview, "Preview on click"))
                .on_hover_text("Plays your test recording with the voice you click")
                .on_disabled_hover_text("Record a test clip in ⏺ Test & record first");
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(format!("🔍 Search {} voices…", PRESETS.len())).desired_width(f32::INFINITY));
        });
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
                .filter(|(_, x)| if q.is_empty() { x.0 == self.tab } else { x.1.to_lowercase().contains(&q) || x.0.to_lowercase().contains(&q) })
                .map(|(i, x)| (x.1.to_string(), x.2, Some(i)))
                .collect();
            if !q.is_empty() {
                v.extend(mine(&self.custom, &q));
            }
            v
        };

        if self.tab == MINE && q.is_empty() {
            card(ui, "", |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.import).hint_text("Paste a share code (VOICE1:…)").desired_width(ui.available_width() - 110.0));
                    if ui.button("📥 Import").clicked() {
                        match dsp::from_code(&self.import) {
                            Some((n, p)) => {
                                self.save_voice(n, p);
                                self.import.clear();
                            }
                            None => self.say("That isn't a valid share code"),
                        }
                    }
                });
                note(ui, "Right-click a saved voice to copy its share code or delete it. Ctrl+Alt+1…9 picks your first 9 saved voices.");
            });
            if items.is_empty() {
                ui.label(RichText::new("No saved voices yet. Pick a voice, tweak it in 🎚 Fine tune, then press 💾 Save.").color(MUTED));
                return;
            }
        } else if items.is_empty() {
            ui.label(RichText::new("No voices match.").color(MUTED));
            return;
        }

        let (mut delete, mut copy, mut play) = (None, None, None);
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
                        play = Some(*p);
                    }
                    let name = label.split_once(' ').map_or(label.as_str(), |x| x.1).to_string();
                    r.context_menu(|ui| {
                        if ui.button("🔗 Copy share code").clicked() {
                            copy = Some(dsp::to_code(&name, p));
                            ui.close();
                        }
                        if preset.is_none() && ui.button("🗑 Delete").clicked() {
                            delete = Some(name.clone());
                            ui.close();
                        }
                    });
                    if n % cols == cols - 1 {
                        ui.end_row();
                    }
                }
            });
        });
        if let Some(d) = delete {
            self.custom.retain(|x| x.0 != d);
        }
        if let Some(c) = copy {
            ui.ctx().copy_text(c);
            self.say("Share code copied");
        }
        if let (Some(p), true) = (play, self.preview) {
            self.play_clip(Some(&p));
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
                    slider(ui, &mut p.mix, 0.0..=1.0, "Strength", "Blend between your normal voice and the effect.");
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
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.new_name).hint_text("Name your voice").desired_width(200.0));
                    let name = self.new_name.trim().to_string();
                    if ui.add_enabled(!name.is_empty(), button("💾 Save to My voices", ACCENT)).clicked() {
                        self.save_voice(name, s.p);
                        self.new_name.clear();
                    }
                    if ui.button("▶ Hear on my clip").on_hover_text("Plays your test recording with these settings").clicked() {
                        if self.links.lab.lock().unwrap().clip.is_empty() {
                            self.page = Page::Lab;
                            self.say("Record a test clip first");
                        } else {
                            self.play_clip(Some(&s.p));
                        }
                    }
                    if ui.button("↺ Reset").clicked() {
                        s.p = PRESETS.get(s.preset).map_or(Params::default(), |x| x.2);
                    }
                });
            });
        });
    }

    fn mic_page(&mut self, ui: &mut egui::Ui, s: &mut Shared, live: bool, problems: &[Problem]) {
        ui.heading("🎤 My mic");
        note(ui, "These settings clean up your real mic. They apply to every voice.");
        egui::ScrollArea::vertical().show(ui, |ui| {
            let st = *self.links.stats.lock().unwrap();
            card(ui, "Level", |ui| {
                level_meter(ui, st.recent_db, live);
                let verdict = if !live {
                    ""
                } else if st.recent_db > -6.0 {
                    "Too loud: lower Mic boost."
                } else if st.recent_db > -30.0 {
                    "✔ Good level."
                } else {
                    "Talk normally… if the bar stays orange, raise Mic boost or use Auto-tune."
                };
                note(ui, verdict);
                if live {
                    note(ui, &if st.floor_db < -90.0 { "Background noise: silent".to_string() } else { format!("Background noise: {:.0} dB", st.floor_db) });
                }
            });

            card(ui, "✨ Auto-tune", |ui| {
                if let Some(t) = self.autotune {
                    let f = t.elapsed().as_secs_f32() / AUTOTUNE_SECS;
                    ui.add(egui::ProgressBar::new(f.min(1.0)).text("Talk normally for 5 seconds…").fill(ACCENT));
                    if f >= 1.0 {
                        self.finish_autotune(s);
                    }
                } else {
                    if ui.add(button("✨ Auto-tune my mic", ACCENT)).clicked() {
                        self.start_autotune();
                    }
                    note(ui, "Talk for 5 seconds; it sets Mic boost and the noise gate for you.");
                }
                if !self.autotune_msg.is_empty() {
                    ui.label(&self.autotune_msg);
                }
            });

            card(ui, "Sound style", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (name, m) in MIC_PRESETS {
                        let on = (m.lowcut, m.bass, m.presence, m.air, m.comp) == (s.mic.lowcut, s.mic.bass, s.mic.presence, s.mic.air, s.mic.comp);
                        if ui.add(egui::Button::new(*name).selected(on)).clicked() {
                            s.mic = Mic { gain: s.mic.gain, gate_db: s.mic.gate_db, ..*m };
                        }
                    }
                });
            });

            ui.columns(2, |c| {
                card(&mut c[0], "Volume & noise", |ui| {
                    slider(ui, &mut s.mic.gain, 0.0..=8.0, "Mic boost", "Raise if your voice is quiet.");
                    slider(ui, &mut s.mic.gate_db, -80.0..=-20.0, "Noise gate dB", "Mutes background noise between words. -80 = off.");
                    log_slider(ui, &mut s.mic.lowcut, 20.0..=300.0, "Rumble cut Hz");
                    slider(ui, &mut s.mic.comp, 0.0..=1.0, "Compressor", "Evens out loud and quiet words.");
                });
                card(&mut c[1], "Tone (EQ)", |ui| {
                    slider(ui, &mut s.mic.bass, -12.0..=12.0, "Bass dB", "Warmth and body.");
                    slider(ui, &mut s.mic.presence, -12.0..=12.0, "Presence dB", "Clarity: makes words easier to understand.");
                    slider(ui, &mut s.mic.air, -12.0..=12.0, "Air dB", "Sparkle and crispness.");
                    if ui.button("↺ Reset mic").clicked() {
                        s.mic = Mic { gain: s.mic.gain, gate_db: s.mic.gate_db, ..Mic::default() };
                    }
                });
            });
            for p in problems {
                self.problem_row(ui, s, p);
            }
        });
    }

    fn lab_page(&mut self, ui: &mut egui::Ui, s: &mut Shared, live: bool) {
        ui.heading("🎧 Test & record");
        note(ui, "Record yourself once, then hear it back with any voice: no need to keep talking.");
        let (recording, secs, has_clip) = {
            let lab = self.links.lab.lock().unwrap();
            (lab.recording, lab.clip.len() as f32 / lab.sr.max(1) as f32, !lab.clip.is_empty())
        };
        if recording {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            card(ui, "1  Record", |ui| {
                ui.horizontal(|ui| {
                    if recording {
                        if ui.add_sized([150.0, 40.0], button("⏹ Stop", DANGER)).clicked() {
                            self.links.lab.lock().unwrap().recording = false;
                        }
                    } else if ui.add_sized([150.0, 40.0], button("⏺ Record", ACCENT)).clicked() {
                        self.ensure_live();
                        let mut lab = self.links.lab.lock().unwrap();
                        lab.clip.clear();
                        lab.recording = true;
                    }
                    let f = secs / audio::MAX_CLIP_SECS as f32;
                    ui.add(egui::ProgressBar::new(f).text(format!("{secs:.1} s / {} s", audio::MAX_CLIP_SECS)).fill(if recording { DANGER } else { ACCENT_DIM }));
                });
                note(ui, "Say a sentence or two in your normal voice. Records your cleaned-up mic, without voice effects.");
            });

            card(ui, "2  Listen", |ui| {
                ui.add_enabled_ui(has_clip && !recording, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.add(button("▶ With current voice", ACCENT)).clicked() {
                            self.play_clip(Some(&s.p));
                        }
                        if ui.button("▶ My real voice").clicked() {
                            self.play_clip(None);
                        }
                        if ui.button("■ Stop playback").clicked() {
                            self.player = None;
                        }
                    });
                    ui.checkbox(&mut self.preview, "Preview voices on click (on the 🎭 Voices page)");
                    note(ui, &format!("Plays on: {}", if self.monitor_on { name_of(&self.outputs, self.monitor_dev) } else { "your Windows default output".into() }));
                });
                if !has_clip {
                    note(ui, "Record something first.");
                }
            });

            card(ui, "3  Save", |ui| {
                ui.add_enabled_ui(has_clip && !recording, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("💾 Save WAV with current voice").clicked() {
                            let (clip, sr) = {
                                let lab = self.links.lab.lock().unwrap();
                                (lab.clip.clone(), lab.sr)
                            };
                            let dir = system::recordings_dir();
                            let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                            let path = dir.join(format!("voice-{secs}.wav"));
                            let res = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, audio::wav(&audio::render(&clip, sr, &s.p), sr)));
                            self.say(match res {
                                Ok(()) => format!("Saved {}", path.display()),
                                Err(e) => format!("Couldn't save: {e}"),
                            });
                        }
                        if ui.button("📂 Open folder").clicked() {
                            let dir = system::recordings_dir();
                            let _ = std::fs::create_dir_all(&dir);
                            system::open(&dir.display().to_string());
                        }
                    });
                });
            });

            card(ui, "🎧 Hear yourself live", |ui| {
                if self.monitor_on {
                    ui.label(RichText::new(format!("✔ On: {}", name_of(&self.outputs, self.monitor_dev))).color(LIVE));
                    slider(ui, &mut s.monitor, 0.0..=1.5, "Headphone volume", "");
                    if ui.button("Turn off").clicked() {
                        self.monitor_on = false;
                        if live {
                            self.restart();
                        }
                    }
                } else if ui.add(button("🎧 Hear myself now", ACCENT)).clicked() {
                    self.monitor_on = true;
                    if live {
                        self.restart();
                    } else {
                        self.toggle();
                    }
                }
                note(ui, "Plays your changed voice in your headphones as you talk. Pick which device in ⚙ Setup.");
            });
        });
    }

    fn device_combo(ui: &mut egui::Ui, id: &str, selected: &mut usize, list: &[String]) {
        egui::ComboBox::from_id_salt(id)
            .width(ui.available_width() - 50.0)
            .truncate()
            .show_index(ui, selected, list.len(), |i| list[i].clone());
    }

    fn setup_page(&mut self, ui: &mut egui::Ui, s: &mut Shared, live: bool, problems: &[Problem]) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            if !self.setup_done {
                ui.heading("👋 Welcome! Three quick steps:");
                ui.add_space(4.0);
            } else if !problems.is_empty() {
                ui.label(RichText::new("🩺 Check-up").strong().size(16.0));
            }
            for p in problems {
                self.problem_row(ui, s, p);
            }
            if self.setup_done && problems.is_empty() {
                ui.label(RichText::new("✔ Everything looks good.").color(LIVE));
            }
            card(ui, "1  🎤 Your microphone", |ui| {
                ui.add_enabled_ui(!live, |ui| Self::device_combo(ui, "in", &mut self.input, &self.inputs));
                let st = *self.links.stats.lock().unwrap();
                level_meter(ui, st.recent_db, live);
                ui.horizontal(|ui| {
                    if ui.button("✨ Auto-tune my mic").clicked() {
                        self.start_autotune();
                    }
                    note(ui, "More mic settings in 🎤 My mic.");
                });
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
                        if ui.add_enabled(!live, button("🎮 Send my voice to Discord / games", ACCENT)).clicked() {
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
                        if ui.add(button("⬇ Install virtual cable (one click)", ACCENT)).clicked() {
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
                    note(ui, "Hotkeys (work in games too): Ctrl+Alt+V effect on/off · Ctrl+Alt+← / → previous / next voice · Ctrl+Alt+1…9 your saved voices");
                }
                ui.horizontal(|ui| {
                    if ui.button("🔊 Windows sound settings").clicked() {
                        system::open("ms-settings:sound");
                    }
                    if ui.button("🔒 Mic privacy settings").clicked() {
                        system::open("ms-settings:privacy-microphone");
                    }
                });
            });

            if !self.setup_done {
                let b = button("✔ Done, pick a voice", LIVE);
                if ui.add_sized([ui.available_width(), 40.0], b).clicked() {
                    self.setup_done = true;
                    self.page = Page::Voices;
                    self.ensure_live();
                }
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let live = self.engine.is_some();
        if live || self.autotune.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
        // Edit a copy so the audio thread never waits on the UI.
        let orig = *self.links.shared.lock().unwrap();
        let mut s = orig;
        for (i, f) in s.favs.iter_mut().enumerate() {
            *f = self.custom.get(i).map(|x| x.1);
        }
        let problems = health::diagnose(&self.facts(&s));

        egui::Panel::left("side")
            .exact_size(230.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(PANEL).inner_margin(14))
            .show(ui, |ui| self.sidebar(ui, &mut s, live, &problems));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(16))
            .show(ui, |ui| {
                self.banners(ui, &mut s, &problems);
                match self.page {
                    Page::Voices => self.voices_page(ui, &mut s),
                    Page::Tune => self.tune_page(ui, &mut s),
                    Page::Mic => self.mic_page(ui, &mut s, live, &problems),
                    Page::Lab => self.lab_page(ui, &mut s, live),
                    Page::Setup => self.setup_page(ui, &mut s, live, &problems),
                }
            });

        // Only write back if the UI changed something, so hotkey changes made meanwhile survive.
        if s != orig {
            *self.links.shared.lock().unwrap() = s;
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let s = *self.links.shared.lock().unwrap();
        let saved = Saved {
            input: name_of(&self.inputs, self.input),
            output: name_of(&self.outputs, self.output),
            monitor_dev: name_of(&self.outputs, self.monitor_dev),
            monitor_on: self.monitor_on,
            monitor_vol: s.monitor,
            params: s.p,
            preset: s.preset,
            mic: s.mic,
            volume: s.volume,
            auto_start: self.auto_start,
            preview: self.preview,
            custom: self.custom.clone(),
            setup_done: self.setup_done,
        };
        eframe::set_value(storage, eframe::APP_KEY, &saved);
    }
}

fn main() -> eframe::Result {
    // The installer runs `voice.exe --install-cable` when the user ticks that box.
    if std::env::args().any(|a| a == "--install-cable") {
        let r = system::install_cable();
        if let Err(e) = &r {
            eprintln!("{e}"); // seen only when the caller redirects stderr (CI)
        }
        std::process::exit(r.is_ok() as i32 ^ 1);
    }
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Voice Changer")
            .with_inner_size([960.0, 680.0])
            .with_min_inner_size([760.0, 540.0]),
        ..Default::default()
    };
    let r = eframe::run_native("Voice Changer", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))));
    update::relaunch_if_updated();
    r
}
