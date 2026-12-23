#![windows_subsystem = "windows"]
// egui UI with painted icons (icons.rs). Skipped: tray icon, soundboard, AI voice models.
mod ai;
mod audio;
mod convert;
mod dsp;
mod health;
mod hub;
mod icons;
mod system;
mod update;

use audio::{Engine, Links, Shared, Stats};
use dsp::{ADDONS, GROUPS, MIC_PRESETS, Mic, PRESETS, Params};
use eframe::egui::{self, Color32, FontFamily, FontId, Rect, RichText, Sense, Stroke, StrokeKind, TextFormat, Vec2, Widget, pos2, text::LayoutJob, vec2};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use health::{Facts, Fix, Problem};
use icons::Icon;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use update::Release;

const ACCENT: Color32 = Color32::from_rgb(124, 92, 255);
const ACCENT_LIGHT: Color32 = Color32::from_rgb(167, 139, 250);
const ACCENT_DIM: Color32 = Color32::from_rgb(76, 58, 150);
const LIVE: Color32 = Color32::from_rgb(34, 197, 94);
const AMBER: Color32 = Color32::from_rgb(245, 158, 11);
const DANGER: Color32 = Color32::from_rgb(239, 68, 68);
const WARN: Color32 = Color32::from_rgb(248, 113, 113);
const BG: Color32 = Color32::from_rgb(13, 13, 19);
const SIDE: Color32 = Color32::from_rgb(18, 18, 26);
const CARD: Color32 = Color32::from_rgb(23, 23, 32);
const INPUT: Color32 = Color32::from_rgb(16, 16, 23);
const SOFT: Color32 = Color32::from_rgb(33, 33, 45);
const SOFT_HOV: Color32 = Color32::from_rgb(45, 45, 60);
const BORDER: Color32 = Color32::from_rgb(37, 37, 50);
const TEXT: Color32 = Color32::from_rgb(232, 232, 240);
const MUTED: Color32 = Color32::from_rgb(139, 139, 160);
const MINE: &str = "My voices";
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
    base: Option<Params>,
    ai_voice: String,
    ai_key: f32,
    ai_auto: bool,
    as_mic: bool,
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
            base: None,
            ai_voice: String::new(),
            ai_key: 0.0,
            ai_auto: true,
            as_mic: true,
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
    Ai,
    Tune,
    Mic,
    Lab,
    Setup,
}

/// Converts a .pth/.zip into <name>.onnx in the models folder; returns the speech encoder that voice needs.
fn convert_file(path: &std::path::Path, name: &str) -> Result<&'static str, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let (kind, onnx) = convert::convert(&bytes, &convert::TEMPLATES).map_err(|e| e.to_string())?;
    std::fs::write(ai::dir().join(format!("{name}.onnx")), onnx).map_err(|e| e.to_string())?;
    Ok(ai::ENCODERS[kind.starts_with("v1") as usize])
}

fn missing_encoders(mut encoders: Vec<&str>) -> Vec<(String, String)> {
    encoders.sort();
    encoders.dedup();
    encoders.into_iter().filter(|e| !ai::dir().join(e).exists()).map(|e| (e.to_string(), format!("{}{e}", ai::ENCODER_URL))).collect()
}

/// Downloads (file name, URL) pairs into the models folder with Windows' curl.exe, one by one.
/// .pth / .zip voices are converted to .onnx, and the speech encoder they need is fetched too when missing.
fn get_files(state: &Mutex<String>, ctx: &egui::Context, files: Vec<(String, String)>) -> Result<(), String> {
    let dir = ai::dir();
    let mut queue: std::collections::VecDeque<_> = files.into();
    while let Some((name, url)) = queue.pop_front() {
        *state.lock().unwrap() = format!("Downloading {name}… ({} more after this) Big files take a few minutes.", queue.len());
        ctx.request_repaint();
        let part = dir.join("download.part");
        let ok = std::fs::create_dir_all(&dir).is_ok() && system::hidden("curl").args(["-fsSL", "-o"]).arg(&part).arg(&url).status().is_ok_and(|s| s.success());
        if !ok {
            let _ = std::fs::remove_file(&part);
            return Err(format!("Downloading {name} failed. Check your internet and try again."));
        }
        let lower = name.to_lowercase();
        if lower.ends_with(".pth") || lower.ends_with(".zip") {
            *state.lock().unwrap() = format!("Converting {name}…");
            ctx.request_repaint();
            let stem = name.rsplit_once('.').map_or(name.as_str(), |s| s.0);
            let r = convert_file(&part, stem);
            let _ = std::fs::remove_file(&part);
            let enc = r.map_err(|e| format!("Couldn't convert {name}: {e}"))?;
            for f in missing_encoders(vec![enc]) {
                if !queue.contains(&f) {
                    queue.push_back(f);
                }
            }
        } else {
            std::fs::rename(&part, dir.join(&name)).map_err(|e| format!("Saving {name} failed: {e}"))?;
        }
    }
    Ok(())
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
    /// Voice the add-ons sit on; removing an add-on restores its fields from here.
    /// shortcut: hotkey voice changes do not update it, so an add-on removed after one restores the older voice's fields; move hotkeys into App if that bites.
    base: Params,
    mix: (usize, usize, f32), // indexes into all_voices() and the blend amount
    hotkeys: Option<GlobalHotKeyManager>,
    meter: f32,
    autotune: Option<Instant>,
    autotune_msg: String,
    toast: Option<(String, Instant)>,
    ai_voice: String, // running AI voice model, empty when off
    ai_models: Vec<String>,
    ai_dl: Arc<Mutex<String>>, // speech encoder download progress, empty when idle
    hub: Arc<Mutex<(Option<Vec<hub::Hit>>, String)>>, // voice search listing once loaded, and its status
    hub_q: String,
    as_mic: bool, // make the cable the Windows default mic while the voice is on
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
        system::restore_mic(); // if the app was killed last time
        let saved: Saved = cc.storage.and_then(|s| eframe::get_value(s, eframe::APP_KEY)).unwrap_or_default();
        let shared = Arc::new(Mutex::new(Shared {
            p: saved.params,
            preset: saved.preset.min(PRESETS.len() - 1),
            mic: saved.mic,
            volume: saved.volume,
            bypass: false,
            monitor: saved.monitor_vol,
            favs: [None; 9],
            ai_key: saved.ai_key,
            ai_auto: saved.ai_auto,
        }));
        let tab = PRESETS.iter().find(|x| x.2 == saved.params).map_or(GROUPS[0], |x| x.0).to_string();
        let mut app = Self {
            links: Links {
                shared,
                level: Arc::new(AtomicU32::new(0)),
                stats: Default::default(),
                lab: Default::default(),
                error: Default::default(),
                ai: Default::default(),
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
            base: saved.base.unwrap_or(saved.params),
            mix: (PRESETS.iter().position(|x| x.1 == "Woman").unwrap_or(0), PRESETS.iter().position(|x| x.1 == "Robot").unwrap_or(0), 0.0),
            hotkeys: None,
            meter: 0.0,
            autotune: None,
            autotune_msg: String::new(),
            toast: None,
            ai_voice: String::new(),
            ai_models: ai::list(&ai::dir()),
            ai_dl: Default::default(),
            hub: Default::default(),
            hub_q: String::new(),
            as_mic: saved.as_mic,
        };
        if app.ai_models.contains(&saved.ai_voice) {
            app.set_ai(Some(saved.ai_voice));
        }
        app.refresh(&saved.input, &saved.output, &saved.monitor_dev);
        app.hotkeys = hotkeys(app.links.shared.clone(), app.links.ai.clone(), cc.egui_ctx.clone());

        let (state, ctx) = (app.update.clone(), cc.egui_ctx.clone());
        // Checks at start and every 6 hours: the app often stays open in the tray for days.
        std::thread::spawn(move || loop {
            let r = update::check();
            let mut st = state.lock().unwrap();
            if !matches!(*st, Update::Installing) {
                *st = match (r, &*st) {
                    (Ok(Some(r)), _) => Update::Available(r),
                    (Ok(None), _) => Update::UpToDate,
                    (Err(_), Update::Available(old)) => Update::Available(old.clone()), // offline now: keep the offer
                    (Err(e), _) => Update::Failed(e),
                };
            }
            drop(st);
            ctx.request_repaint();
            std::thread::sleep(Duration::from_secs(6 * 3600));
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
            match audio::start(&input, &output, monitor.as_deref(), self.as_mic, &self.links) {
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

    /// "Hear myself": also play the changed voice on the headphones device.
    fn set_monitor(&mut self, on: bool) {
        self.monitor_on = on;
        if self.engine.is_some() {
            self.restart();
        }
    }

    /// Starts the named AI voice model, or stops the running one with None.
    fn set_ai(&mut self, name: Option<String>) {
        *self.links.ai.lock().unwrap() = name.as_ref().map(|n| ai::start(&ai::dir(), n));
        self.ai_voice = name.unwrap_or_default();
    }

    /// Copies dropped .onnx files into the models folder; converts .pth/.zip RVC checkpoints in the background.
    fn add_ai_files(&mut self, files: &[std::path::PathBuf], ctx: &egui::Context) {
        let dir = ai::dir();
        let _ = std::fs::create_dir_all(&dir);
        let ext = |f: &std::path::PathBuf| f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let onnx: Vec<_> = files.iter().filter(|f| ext(f) == "onnx").collect();
        let copied = onnx.iter().filter(|f| f.file_name().is_some_and(|n| std::fs::copy(f, dir.join(n)).is_ok())).count();
        let pth: Vec<_> = files.iter().filter(|f| ext(f) == "pth" || ext(f) == "zip").cloned().collect();
        self.ai_models = ai::list(&dir);
        self.page = Page::Ai;
        if !pth.is_empty() {
            let (state, ctx) = (self.ai_dl.clone(), ctx.clone());
            std::thread::spawn(move || {
                let (mut errors, mut encoders) = (vec![], vec![]);
                for f in pth {
                    let name = f.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    *state.lock().unwrap() = format!("Converting {name}…");
                    ctx.request_repaint();
                    match convert_file(&f, &name) {
                        Ok(enc) => encoders.push(enc),
                        Err(e) => errors.push(format!("{name}: {e}")),
                    }
                }
                let r = get_files(&state, &ctx, missing_encoders(encoders));
                *state.lock().unwrap() = if !errors.is_empty() { format!("Couldn't convert {}", errors.join("; ")) } else { r.err().unwrap_or_default() };
                ctx.request_repaint();
            });
        } else {
            self.say(if onnx.is_empty() { "Drop .onnx, .pth or .zip voice models".to_string() } else { format!("Added {copied} AI voice file(s)") });
        }
    }

    /// Downloads (file name to save, URL) pairs into the models folder in the background; see get_files.
    fn download(&self, ctx: &egui::Context, files: Vec<(String, String)>) {
        let (state, ctx) = (self.ai_dl.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = get_files(&state, &ctx, files);
            *state.lock().unwrap() = r.err().unwrap_or_default();
            ctx.request_repaint();
        });
    }

    fn ensure_live(&mut self) {
        if self.engine.is_none() {
            self.toggle();
        }
    }

    fn say(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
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
        st.speech = (0.0, 0.0);
        drop(st);
        self.autotune = Some(Instant::now());
        self.autotune_msg.clear();
        self.page = Page::Mic;
    }

    /// After 5 s of talking: boost so speech averages -26 dB (peaks near -10), gate just above the room noise.
    fn finish_autotune(&mut self, s: &mut Shared) {
        let st = *self.links.stats.lock().unwrap();
        self.autotune = None;
        // Only what the voice detector took for speech: one key click used to set the boost far too low.
        let speech_db = 10.0 * (st.speech.0 / st.speech.1.max(1.0) + 1e-12).log10() as f32;
        if speech_db < -70.0 || st.speech.1 < 0.5 * self.links.lab.lock().unwrap().sr as f64 {
            self.autotune_msg = "Didn't hear you. Check your mic in Setup, then try again.".into();
            return;
        }
        let gain = 10f32.powf((-26.0 - speech_db) / 20.0).clamp(0.25, 8.0);
        let g = 20.0 * gain.log10();
        let noise = st.min_raw_db + g;
        // Noise cancel already removes room noise; a gate on top would only chop quiet words.
        let gate = if noise < -65.0 || s.mic.denoise > 0.0 { -80.0 } else { (noise + 8.0).min(st.max_raw_db + g - 15.0).clamp(-80.0, -30.0) };
        s.mic.gain = gain;
        s.mic.gate_db = gate;
        self.autotune_msg = format!(
            "Done: mic boost ×{gain:.1}, noise gate {}.",
            if s.mic.denoise > 0.0 { "off (noise cancel handles room noise)".to_string() } else if gate <= -80.0 { "off (your room is quiet)".to_string() } else { format!("{gate:.0} dB") }
        );
    }

    fn facts(&self, s: &Shared) -> Facts {
        let st: Stats = *self.links.stats.lock().unwrap();
        Facts {
            live: self.engine.is_some(),
            secs_live: self.live_since.elapsed().as_secs_f32(),
            stalled: st.last.is_some_and(|t| t.elapsed() > Duration::from_millis(1500)),
            talk_db: st.talk_db,
            raw_floor_db: st.raw_floor_db,
            floor_db: st.floor_db,
            clips: st.clips,
            gate_on: s.mic.gate_db > -80.0,
            noise_cancel: s.mic.denoise > 0.0,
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
            Fix::EnableMonitor => self.set_monitor(true),
            Fix::NoiseCancel => s.mic.denoise = 1.0,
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
fn hotkeys(shared: Arc<Mutex<Shared>>, ai: Arc<Mutex<Option<ai::Live>>>, ctx: egui::Context) -> Option<GlobalHotKeyManager> {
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
        let (n, old) = (PRESETS.len(), s.p);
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
        let picked = s.p != old;
        drop(s);
        if picked {
            *ai.lock().unwrap() = None; // an AI voice would keep playing over the voice you just picked
        }
        ctx.request_repaint();
    }));
    Some(m)
}

fn bold_family() -> FontFamily {
    FontFamily::Name("bold".into())
}

fn bold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(FontId::new(size, bold_family())).color(TEXT)
}

fn style(ctx: &egui::Context) {
    // Inter (SIL Open Font License, assets/OFL.txt); egui's own fonts stay as fallback for arrows and symbols.
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("inter".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/inter-400.ttf"))));
    fonts.font_data.insert("inter-bold".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/inter-600.ttf"))));
    let prop = fonts.families.get_mut(&FontFamily::Proportional).unwrap();
    prop.insert(0, "inter".into());
    let bold: Vec<String> = std::iter::once("inter-bold".to_string()).chain(prop.iter().skip(1).cloned()).collect();
    fonts.families.insert(bold_family(), bold);
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Dark); // ignore Windows light mode: the colors below are for dark only
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.slider_width = 180.0;
        s.spacing.slider_rail_height = 6.0;
        s.spacing.interact_size.y = 28.0;
        for (t, f) in s.text_styles.iter_mut() {
            *f = match t {
                egui::TextStyle::Heading => FontId::new(24.0, bold_family()),
                egui::TextStyle::Small => FontId::proportional(12.0),
                egui::TextStyle::Monospace => FontId::monospace(13.0),
                _ => FontId::proportional(14.0),
            };
        }
        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.window_fill = SIDE;
        v.window_stroke = Stroke::new(1.0, BORDER);
        v.window_corner_radius = 12.into();
        v.menu_corner_radius = 10.into();
        v.extreme_bg_color = INPUT;
        v.selection.bg_fill = ACCENT;
        v.selection.stroke = Stroke::new(1.0, ACCENT_LIGHT);
        v.hyperlink_color = ACCENT_LIGHT;
        v.slider_trailing_fill = true;
        v.handle_shape = egui::style::HandleShape::Circle;
        v.widgets.noninteractive.fg_stroke.color = TEXT;
        v.widgets.noninteractive.bg_stroke.color = BORDER;
        let w = &mut v.widgets;
        for (st, fill, stroke) in [(&mut w.inactive, SOFT, BORDER), (&mut w.hovered, SOFT_HOV, ACCENT_DIM), (&mut w.active, SOFT_HOV, ACCENT), (&mut w.open, SOFT_HOV, ACCENT_DIM)] {
            st.corner_radius = 9.into();
            st.weak_bg_fill = fill;
            st.bg_fill = fill;
            st.bg_stroke = Stroke::new(1.0, stroke);
            st.fg_stroke.color = TEXT;
            st.expansion = 0.0;
        }
    });
}

fn group_color(g: &str) -> Color32 {
    let rgb = |r, g, b| Color32::from_rgb(r, g, b);
    match g {
        "Realistic" => rgb(96, 165, 250),
        "Characters" => rgb(251, 191, 36),
        "Anime" => rgb(244, 114, 182),
        "Gaming" => rgb(52, 211, 153),
        "Movie & TV" => rgb(251, 146, 60),
        "Creatures" => rgb(248, 113, 113),
        "Sci-fi" => rgb(34, 211, 238),
        "Fun" => rgb(163, 230, 53),
        "Holiday" => rgb(232, 121, 249),
        "Places" => rgb(129, 140, 248),
        "Retro" => rgb(250, 204, 21),
        "Bad mic" => rgb(148, 163, 184),
        _ => ACCENT_LIGHT,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Primary(Color32),
    Soft,
    Ghost,
    Chip(bool),
}

fn btn(ui: &mut egui::Ui, icon: Option<Icon>, text: &str, look: Look) -> egui::Response {
    btn_sized(ui, icon, text, look, None, 14.0)
}

/// Rounded button with an optional painted icon before the text.
fn btn_sized(ui: &mut egui::Ui, icon: Option<Icon>, text: &str, look: Look, size: Option<Vec2>, font: f32) -> egui::Response {
    let font = FontId::new(font, bold_family());
    let isz = font.size + 2.0;
    let text_w = if text.is_empty() { 0.0 } else { ui.painter().layout_no_wrap(text.to_string(), font.clone(), TEXT).size().x };
    let gap = if icon.is_some() && !text.is_empty() { 8.0 } else { 0.0 };
    let content = text_w + icon.map_or(0.0, |_| isz) + gap;
    let size = size.unwrap_or(vec2(content + if text.is_empty() { 18.0 } else { 28.0 }, 34.0));
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    let enabled = ui.is_enabled();
    let hov = r.hovered() && enabled;
    let (fill, fg, stroke) = match look {
        Look::Primary(c) => (if hov { c.lerp_to_gamma(Color32::WHITE, 0.12) } else { c }, Color32::WHITE, Stroke::NONE),
        Look::Soft => (if hov { SOFT_HOV } else { SOFT }, TEXT, Stroke::new(1.0, BORDER)),
        Look::Ghost => (if hov { SOFT } else { Color32::TRANSPARENT }, if hov { TEXT } else { MUTED }, Stroke::NONE),
        Look::Chip(true) => (ACCENT, Color32::WHITE, Stroke::NONE),
        Look::Chip(false) => (if hov { SOFT_HOV } else { SOFT }, if hov { TEXT } else { MUTED }, Stroke::NONE),
    };
    let radius = if matches!(look, Look::Chip(_)) { rect.height() / 2.0 } else { 10.0 };
    let a = if enabled { 1.0 } else { 0.4 };
    let (fill, fg) = (fill.gamma_multiply(a), fg.gamma_multiply(a));
    let p = ui.painter();
    p.rect(rect, radius, fill, stroke, StrokeKind::Inside);
    let x0 = rect.center().x - content / 2.0;
    if let Some(i) = icon {
        icons::paint(p, Rect::from_center_size(pos2(x0 + isz / 2.0, rect.center().y), vec2(isz, isz)), i, fg);
    }
    if !text.is_empty() {
        let g = p.layout_no_wrap(text.to_string(), font, fg);
        p.galley(pos2(x0 + content - text_w, rect.center().y - g.size().y / 2.0), g, fg);
    }
    if enabled { r.on_hover_cursor(egui::CursorIcon::PointingHand) } else { r }
}

/// iOS-style switch with a clickable label.
fn toggle(ui: &mut egui::Ui, on: &mut bool, text: &str) -> egui::Response {
    ui.horizontal(|ui| {
        let (rect, sw) = ui.allocate_exact_size(vec2(38.0, 22.0), Sense::click());
        let label = ui.add(egui::Label::new(RichText::new(text).color(TEXT)).sense(Sense::click()));
        let mut r = sw.clone() | label.clone();
        if sw.clicked() || label.clicked() {
            *on = !*on;
            r.mark_changed();
        }
        let t = ui.ctx().animate_bool_responsive(sw.id, *on);
        let a = if ui.is_enabled() { 1.0 } else { 0.4 };
        let p = ui.painter();
        p.rect_filled(rect, 11.0, SOFT_HOV.lerp_to_gamma(ACCENT, t).gamma_multiply(a));
        p.circle_filled(pos2(egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t), rect.center().y), 8.0, Color32::WHITE.gamma_multiply(a));
        r.on_hover_cursor(egui::CursorIcon::PointingHand)
    })
    .inner
}

/// Small painted icon followed by text.
fn icon_label(ui: &mut egui::Ui, icon: Icon, text: &str, color: Color32) -> egui::Response {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
        icons::paint(ui.painter(), rect, icon, color);
        ui.add(egui::Label::new(RichText::new(text).color(color)).wrap())
    })
    .inner
}

/// Rounded square with an icon in it: the app logo and voice avatars.
fn badge(ui: &egui::Ui, center: egui::Pos2, size: f32, icon: Icon, color: Color32, strong: bool) {
    let p = ui.painter();
    p.rect_filled(Rect::from_center_size(center, vec2(size, size)), size * 0.3, if strong { color } else { color.gamma_multiply(0.18) });
    icons::paint(p, Rect::from_center_size(center, vec2(size * 0.55, size * 0.55)), icon, if strong { Color32::WHITE } else { color });
}

fn page_title(ui: &mut egui::Ui, title: &str, sub: &str) {
    ui.label(bold(title, 24.0));
    if !sub.is_empty() {
        ui.label(RichText::new(sub).color(MUTED));
    }
    ui.add_space(8.0);
}

fn card<R>(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let r = egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(14)
        .inner_margin(18)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() {
                ui.label(bold(title, 15.0));
                ui.add_space(4.0);
            }
            body(ui)
        })
        .inner;
    ui.add_space(6.0);
    r
}

/// Numbered step heading for the setup page.
fn step(ui: &mut egui::Ui, n: u8, title: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 12.0, ACCENT.gamma_multiply(0.22));
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, n.to_string(), FontId::new(13.0, bold_family()), ACCENT_LIGHT);
        ui.label(bold(title, 15.0));
    });
    ui.add_space(4.0);
}

fn nav(ui: &mut egui::Ui, icon: Icon, text: &str, on: bool) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    let hov = r.hovered();
    let p = ui.painter();
    if on {
        p.rect_filled(rect, 10.0, ACCENT.gamma_multiply(0.16));
        p.rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 8.0), vec2(3.0, 18.0)), 2.0, ACCENT);
    } else if hov {
        p.rect_filled(rect, 10.0, SOFT);
    }
    let c = if on || hov { TEXT } else { MUTED };
    icons::paint(p, Rect::from_center_size(pos2(rect.min.x + 24.0, rect.center().y), vec2(18.0, 18.0)), icon, if on { ACCENT_LIGHT } else { c });
    p.text(pos2(rect.min.x + 44.0, rect.center().y), egui::Align2::LEFT_CENTER, text, FontId::new(14.5, bold_family()), c);
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Voice card: colored avatar with the group's icon, name below.
fn voice_tile(ui: &mut egui::Ui, name: &str, icon: Icon, color: Color32, selected: bool, w: f32) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(vec2(w, 96.0), Sense::click());
    let hov = r.hovered();
    let (fill, stroke) = if selected {
        (ACCENT.gamma_multiply(0.2), Stroke::new(1.5, ACCENT))
    } else if hov {
        (SOFT, Stroke::new(1.0, SOFT_HOV))
    } else {
        (CARD, Stroke::new(1.0, BORDER))
    };
    ui.painter().rect(rect, 14.0, fill, stroke, StrokeKind::Inside);
    badge(ui, pos2(rect.center().x, rect.min.y + 36.0), 40.0, icon, color, selected);
    let mut job = LayoutJob::single_section(name.to_string(), TextFormat { font_id: FontId::new(13.5, bold_family()), color: TEXT, ..Default::default() });
    job.wrap = egui::text::TextWrapping::truncate_at_width(w - 16.0);
    let g = ui.painter().layout_job(job);
    let truncated = g.elided;
    ui.painter().galley(pos2(rect.center().x - g.size().x / 2.0, rect.min.y + 66.0), g, TEXT);
    let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
    if truncated { r.on_hover_text(name) } else { r }
}

/// Slider sized to leave room for its value box and label in narrow columns.
fn fit(ui: &mut egui::Ui) {
    ui.spacing_mut().slider_width = (ui.available_width() - 185.0).clamp(60.0, 260.0);
}

fn slider(ui: &mut egui::Ui, v: &mut f32, range: std::ops::RangeInclusive<f32>, text: &str, hint: &str) {
    fit(ui);
    let r = egui::Slider::new(v, range).text(RichText::new(text).color(MUTED)).ui(ui);
    if !hint.is_empty() {
        r.on_hover_text(hint);
    }
}

fn log_slider(ui: &mut egui::Ui, v: &mut f32, range: std::ops::RangeInclusive<f32>, text: &str) {
    fit(ui);
    egui::Slider::new(v, range).logarithmic(true).text(RichText::new(text).color(MUTED)).ui(ui);
}

fn note(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).small().color(MUTED));
}

/// Thin rounded bar, `frac` 0..1.
fn bar(ui: &mut egui::Ui, frac: f32, height: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, height / 2.0, SOFT);
    if frac > 0.0 {
        p.rect_filled(Rect::from_min_size(rect.min, vec2(rect.width() * frac.min(1.0), height)), height / 2.0, color);
    }
}

/// dB level bar: green when speech sits in the sweet spot.
fn level_meter(ui: &mut egui::Ui, db: f32, live: bool) {
    let frac = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
    let color = if db > -6.0 { DANGER } else if db > -30.0 { LIVE } else { AMBER };
    bar(ui, if live { frac } else { 0.0 }, 10.0, color);
    note(ui, &if live { format!("{db:.0} dB") } else { "Start the voice to see your level".into() });
}

impl App {
    /// Display name, icon and color of the voice that's on now.
    fn current(&self, p: &Params) -> (String, Icon, Color32) {
        if let Some(x) = self.known(p) {
            return x;
        }
        // A voice plus add-ons, e.g. "Woman + Echo + Bad mic".
        let Some((mut name, icon, color)) = self.known(&self.base) else {
            return ("Custom".into(), Icon::Sliders, MUTED);
        };
        let mut with = self.base;
        for (n, a) in ADDONS {
            if dsp::addon_on(p, a) && !dsp::addon_on(&self.base, a) {
                dsp::set_addon(&mut with, a, true, &self.base);
                name = format!("{name} + {n}");
            }
        }
        with.mix = p.mix;
        if with == *p { (name, icon, color) } else { ("Custom".into(), Icon::Sliders, MUTED) }
    }

    /// Name, icon and color of a preset, saved voice or the current mix of two voices.
    fn known(&self, p: &Params) -> Option<(String, Icon, Color32)> {
        if let Some(x) = PRESETS.iter().find(|x| x.2 == *p) {
            return Some((x.1.to_string(), icons::for_group(x.0), group_color(x.0)));
        }
        if let Some(x) = self.custom.iter().find(|x| x.1 == *p) {
            return Some((x.0.clone(), Icon::Star, ACCENT_LIGHT));
        }
        let all = self.all_voices();
        let (a, b, t) = self.mix;
        let (x, y) = (all.get(a)?, all.get(b)?);
        (dsp::blend(&x.1, &y.1, t) == *p).then(|| (format!("{} + {} mix", x.0, y.0), Icon::Sliders, ACCENT_LIGHT))
    }

    /// Every preset, then My voices: the lists to mix from.
    fn all_voices(&self) -> Vec<(String, Params)> {
        PRESETS.iter().map(|x| (x.1.to_string(), x.2)).chain(self.custom.iter().cloned()).collect()
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, s: &mut Shared, live: bool, problems: &[Problem]) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
            badge(ui, rect.center(), 36.0, Icon::Logo, ACCENT, true);
            ui.label(bold("Voice Changer", 17.0));
        });
        ui.add_space(14.0);

        let (icon, text, fill) = if live { (Icon::Stop, "Stop", DANGER) } else { (Icon::Play, "Start", ACCENT) };
        if btn_sized(ui, Some(icon), text, Look::Primary(fill), Some(vec2(ui.available_width(), 48.0)), 16.0).clicked() {
            self.toggle();
        }
        let peak = f32::from_bits(self.links.level.load(Ordering::Relaxed));
        self.meter = peak.sqrt().min(1.0).max(self.meter * 0.85);
        ui.add_space(2.0);
        bar(ui, if live { self.meter } else { 0.0 }, 6.0, LIVE);

        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(10.0, 18.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 4.0, if live { LIVE } else { MUTED });
            ui.label(RichText::new(if live { "Live" } else { "Off" }).color(if live { LIVE } else { MUTED }));
            let warns = problems.iter().filter(|p| p.warn).count();
            if warns > 0 {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let text = format!("{warns} issue{}", if warns > 1 { "s" } else { "" });
                    if icon_label(ui, Icon::Warning, &text, WARN).interact(Sense::click()).on_hover_text("See Setup").clicked() {
                        self.page = Page::Setup;
                    }
                });
            }
        });
        ui.add_space(6.0);

        let (name, icon, color) = if self.ai_voice.is_empty() { self.current(&s.p) } else { (format!("AI: {}", self.ai_voice), Icon::Sparkle, ACCENT) };
        card(ui, "", |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
                badge(ui, rect.center(), 34.0, icon, color, false);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    note(ui, "Current voice");
                    ui.add(egui::Label::new(bold(name, 14.5)).truncate());
                });
            });
            ui.add_space(2.0);
            let mut on = !s.bypass;
            if toggle(ui, &mut on, "Effect").on_hover_text("Ctrl+Alt+V").changed() {
                s.bypass = !on;
            }
            let mut hear = self.monitor_on;
            if toggle(ui, &mut hear, "Hear myself").on_hover_text("Off: the voice still goes to Discord/games, you just don't hear it.").changed() {
                self.set_monitor(hear);
            }
            ui.spacing_mut().slider_width = ui.available_width() - 64.0;
            egui::Slider::new(&mut s.p.mix, 0.0..=1.0).show_value(false).text(RichText::new("Strength").color(MUTED)).ui(ui).on_hover_text("Blend between your normal voice and the effect.");
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 8.0) / 2.0;
                if btn_sized(ui, Some(Icon::Shuffle), "Random", Look::Soft, Some(vec2(w, 32.0)), 13.0).on_hover_text("Pick a random voice").clicked() {
                    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
                    let i = nanos as usize % PRESETS.len();
                    s.p = PRESETS[i].2;
                    s.preset = i;
                    s.bypass = false;
                    self.base = s.p;
                }
                if btn_sized(ui, Some(Icon::Bookmark), "Save", Look::Soft, Some(vec2(w, 32.0)), 13.0).on_hover_text("Save this voice to My voices").clicked() {
                    let name = match self.current(&s.p).0 {
                        n if n != "Custom" && !self.custom.iter().any(|x| x.0 == n) => n,
                        _ => format!("My voice {}", self.custom.len() + 1),
                    };
                    self.save_voice(name, s.p);
                }
            });
        });

        ui.add_space(4.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        for (page, icon, label) in [
            (Page::Voices, Icon::Logo, "Voices"),
            (Page::Ai, Icon::Sparkle, "AI voices"),
            (Page::Tune, Icon::Sliders, "Fine tune"),
            (Page::Mic, Icon::Mic, "My mic"),
            (Page::Lab, Icon::Headphones, "Test & record"),
            (Page::Setup, Icon::Gear, "Setup"),
        ] {
            if nav(ui, icon, label, self.page == page).clicked() {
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
            if ui.available_height() > 18.0 { // a short window has no room under the menu
                note(ui, &format!("v{} · {status}", env!("CARGO_PKG_VERSION")));
            }
        });
    }

    fn banners(&mut self, ui: &mut egui::Ui, s: &mut Shared, problems: &[Problem]) {
        if let Update::Available(r) = self.update.lock().unwrap().clone() {
            egui::Frame::new().fill(ACCENT).corner_radius(12).inner_margin(12).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    icon_label(ui, Icon::Download, &format!("Version {} is available", r.version), Color32::WHITE);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if btn(ui, None, "Update now", Look::Soft).clicked() {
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
            ui.add_space(8.0);
        }
        if self.page != Page::Setup {
            if let Some(p) = problems.iter().find(|p| p.warn) {
                self.problem_row(ui, s, p);
            }
        }
    }

    fn problem_row(&mut self, ui: &mut egui::Ui, s: &mut Shared, p: &Problem) {
        let (fill, stroke, icon, color) =
            if p.warn { (Color32::from_rgb(44, 20, 26), Color32::from_rgb(92, 34, 42), Icon::Warning, WARN) } else { (CARD, BORDER, Icon::Info, ACCENT_LIGHT) };
        egui::Frame::new().fill(fill).stroke(Stroke::new(1.0, stroke)).corner_radius(12).inner_margin(12).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let fix = p.fix.map(|f| match f {
                Fix::Restart => (f, Icon::Refresh, "Restart audio"),
                Fix::AutoTune => (f, Icon::Sparkle, "Auto-tune mic"),
                Fix::LowerGain => (f, Icon::Speaker, "Lower boost"),
                Fix::OpenPrivacy => (f, Icon::Lock, "Open mic privacy"),
                Fix::EnableMonitor => (f, Icon::Headphones, "Hear myself"),
                Fix::InstallCable => (f, Icon::Download, "Install cable"),
                Fix::NoiseCancel => (f, Icon::Sparkle, "Turn on noise cancel"),
            });
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                    icons::paint(ui.painter(), rect, icon, color);
                    ui.add(egui::Label::new(RichText::new(&p.text).color(if p.warn { WARN } else { TEXT })).wrap());
                },
                |ui| {
                    if let Some((f, icon, label)) = fix {
                        if btn(ui, Some(icon), label, Look::Soft).clicked() {
                            self.apply_fix(f, s, ui.ctx());
                        }
                    }
                },
            );
        });
        ui.add_space(6.0);
    }

    fn voices_page(&mut self, ui: &mut egui::Ui, s: &mut Shared) {
        page_title(ui, "Voices", &format!("{} voices. Click one to use it.", PRESETS.len()));
        ui.horizontal(|ui| {
            let has_clip = !self.links.lab.lock().unwrap().clip.is_empty();
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search voices…").desired_width(ui.available_width() - 190.0).margin(vec2(10.0, 7.0)));
            ui.add_enabled_ui(has_clip, |ui| toggle(ui, &mut self.preview, "Preview on click"))
                .response
                .on_hover_text("Plays your test recording with the voice you click")
                .on_disabled_hover_text("Record a test clip in Test & record first");
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for g in GROUPS.iter().copied().chain([MINE]) {
                let on = self.tab == g && self.search.is_empty();
                if btn_sized(ui, Some(icons::for_group(g)), g, Look::Chip(on), None, 13.0).clicked() {
                    self.tab = g.into();
                    self.search.clear();
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            ui.add_sized(vec2(90.0, 30.0), egui::Label::new(RichText::new("Add on top:").color(MUTED)));
            for (n, a) in ADDONS {
                let on = dsp::addon_on(&s.p, a);
                if btn_sized(ui, Some(if on { Icon::Check } else { Icon::Plus }), n, Look::Chip(on), None, 13.0).clicked() {
                    dsp::set_addon(&mut s.p, a, !on, &self.base);
                    s.bypass = false;
                }
            }
        });
        ui.add_space(8.0);

        // (name, params, preset index or None for My voices)
        let q = self.search.to_lowercase();
        let mine = |c: &[(String, Params)], q: &str| -> Vec<(String, Params, Option<usize>)> {
            c.iter().filter(|x| x.0.to_lowercase().contains(q)).map(|(n, p)| (n.clone(), *p, None)).collect()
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
                    ui.add(egui::TextEdit::singleline(&mut self.import).hint_text("Paste a share code (VOICE1:…)").desired_width(ui.available_width() - 110.0).margin(vec2(10.0, 7.0)));
                    if btn(ui, Some(Icon::Upload), "Import", Look::Soft).clicked() {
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
                ui.label(RichText::new("No saved voices yet. Pick a voice, adjust it in Fine tune, then press Save.").color(MUTED));
                return;
            }
        } else if items.is_empty() {
            ui.label(RichText::new("No voices match.").color(MUTED));
            return;
        }

        let (mut delete, mut copy, mut play) = (None, None, None);
        egui::ScrollArea::vertical().show(ui, |ui| {
            let gap = 10.0;
            let cols = ((ui.available_width() + gap) / (128.0 + gap)).floor().max(1.0) as usize;
            let w = (ui.available_width() - gap * (cols - 1) as f32) / cols as f32;
            egui::Grid::new("voices").spacing([gap, gap]).show(ui, |ui| {
                for (n, (name, p, preset)) in items.iter().enumerate() {
                    let group = preset.map_or(MINE, |i| PRESETS[i].0);
                    let r = voice_tile(ui, name, icons::for_group(group), group_color(group), (s.p == *p || self.base == *p) && !s.bypass, w);
                    if r.clicked() {
                        s.p = *p;
                        s.bypass = false;
                        if let Some(i) = preset {
                            s.preset = *i;
                        }
                        self.base = *p;
                        play = Some(*p);
                    }
                    r.context_menu(|ui| {
                        if ui.button("Copy share code").clicked() {
                            copy = Some(dsp::to_code(name, p));
                            ui.close();
                        }
                        if preset.is_none() && ui.button("Delete").clicked() {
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

    fn ai_page(&mut self, ui: &mut egui::Ui, s: &mut Shared) {
        page_title(ui, "AI voices", "Neural voice models (RVC). Runs on your graphics card when it can.");
        ui.ctx().request_repaint_after(Duration::from_millis(500)); // status and download progress
        let dir = ai::dir();
        self.ai_models = ai::list(&dir); // picks up downloads and files added by hand
        egui::ScrollArea::vertical().show(ui, |ui| {
            card(ui, "", |ui| {
                step(ui, 1, "Get the speech encoder (once)");
                let dl = self.ai_dl.lock().unwrap().clone();
                if !dl.is_empty() {
                    note(ui, &dl);
                } else if ai::ENCODERS.iter().any(|e| dir.join(e).exists()) {
                    icon_label(ui, Icon::Check, "Speech encoder ready", LIVE);
                } else if btn(ui, Some(Icon::Download), "Download speech encoder (380 MB)", Look::Primary(ACCENT)).clicked() {
                    self.download(ui.ctx(), vec![(ai::ENCODERS[0].into(), format!("{}{}", ai::ENCODER_URL, ai::ENCODERS[0]))]);
                }
                note(ui, "ContentVec from Hugging Face (GPL-3.0). Older v1 voices use a second encoder, fetched for you when you add one.");
                ui.add_space(8.0);
                step(ui, 2, "Add voice models");
                note(ui, "Drop RVC voice files (.onnx, or .pth / .zip from RVC and Applio: converted for you) on this window, or put .onnx files in the models folder. Only use voices you have the right to use.");
                note(ui, "Starter voices: Woman 7-9, Man 3-4 and Man 6 from Nekochu/RVC-VCTK_Voice-sample (Apache 2.0, data: VCTK, CC BY 4.0); Woman 6 and Man 5 from Wismut (Apache 2.0); Woman 3 from ozada/onnx_rvc (MIT); Man 1-2 and Woman 4-5 from ampixa/nepali-rvc-voices-v1 (CC BY 4.0, data: ai4bharat/indicvoices_r).");
                let missing: Vec<(String, String)> = ai::STARTER.iter().filter(|(n, _)| !self.ai_models.iter().any(|m| m == n)).map(|(n, url)| (format!("{n}.{}", url.rsplit('.').next().unwrap_or("onnx")), url.to_string())).collect();
                if !missing.is_empty() && self.ai_dl.lock().unwrap().is_empty() && btn(ui, Some(Icon::Download), &format!("Get {} starter voices (55-115 MB each)", missing.len()), Look::Soft).clicked() {
                    self.download(ui.ctx(), missing);
                }
                if btn(ui, Some(Icon::Folder), "Open models folder", Look::Soft).clicked() {
                    let _ = std::fs::create_dir_all(&dir);
                    system::open(&dir.display().to_string());
                }
            });
            card(ui, "Find voices online", |ui| {
                let dl = self.ai_dl.lock().unwrap().clone();
                let busy = !dl.is_empty();
                let r = ui.add(egui::TextEdit::singleline(&mut self.hub_q).hint_text("Search voices, e.g. a character, singer or style").desired_width(f32::INFINITY));
                let (hits, status) = self.hub.lock().unwrap().clone();
                if (r.changed() || r.gained_focus()) && hits.is_none() && status.is_empty() {
                    let (state, ctx) = (self.hub.clone(), ui.ctx().clone());
                    state.lock().unwrap().1 = "Loading the voice list from Hugging Face…".into();
                    std::thread::spawn(move || {
                        *state.lock().unwrap() = match hub::fetch() {
                            Ok(h) => (Some(h), String::new()),
                            Err(e) => (None, format!("{e}. Click the search box to try again.")),
                        };
                        ctx.request_repaint();
                    });
                }
                if !status.is_empty() {
                    note(ui, &status);
                    if status.contains("try again") && r.clicked() {
                        self.hub.lock().unwrap().1.clear();
                    }
                }
                if busy {
                    note(ui, &dl);
                }
                if let Some(hits) = &hits {
                    let found = hub::search(hits, &self.hub_q, 40);
                    if !self.hub_q.trim().is_empty() {
                        note(ui, &format!("{} result(s){}", found.len(), if found.len() == 40 { " shown: add words to narrow it down" } else { "" }));
                    }
                    for h in found {
                        let name = h.name();
                        ui.horizontal(|ui| {
                            let have = self.ai_models.iter().any(|m| *m == name);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if have {
                                    icon_label(ui, Icon::Check, "Added", LIVE);
                                } else if ui.add_enabled_ui(!busy, |ui| btn(ui, Some(Icon::Download), "Get", Look::Soft)).inner.clicked() {
                                    self.download(ui.ctx(), vec![(format!("{name}.{}", h.ext()), h.url())]);
                                }
                                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    ui.label(RichText::new(&name).strong());
                                    ui.add(egui::Label::new(RichText::new(format!("{}  ·  {}", h.repo, h.file)).color(MUTED).small()).truncate());
                                });
                            });
                        });
                    }
                }
                note(ui, "Voices made by the community on Hugging Face. Only use voices you have the right to use.");
            });
            card(ui, "Your AI voices", |ui| {
                if self.ai_models.is_empty() {
                    note(ui, "No voice models yet.");
                }
                let gap = 10.0;
                let cols = ((ui.available_width() + gap) / (128.0 + gap)).floor().max(1.0) as usize;
                let w = (ui.available_width() - gap * (cols - 1) as f32) / cols as f32;
                egui::Grid::new("ai_voices").spacing([gap, gap]).show(ui, |ui| {
                    for (n, name) in self.ai_models.clone().into_iter().enumerate() {
                        let on = self.ai_voice == name;
                        let lower = name.to_lowercase();
                        let color = if lower.contains("woman") { group_color("Anime") } else if lower.contains("man") { group_color("Realistic") } else { ACCENT_LIGHT };
                        if voice_tile(ui, &name, Icon::Sparkle, color, on, w).clicked() {
                            self.set_ai((!on).then_some(name));
                            if !on {
                                s.bypass = false;
                                self.ensure_live();
                            }
                        }
                        if (n + 1) % cols == 0 {
                            ui.end_row();
                        }
                    }
                });
            });
            if !self.ai_voice.is_empty() {
                card(ui, "Now playing", |ui| {
                    let st = self.links.ai.lock().unwrap().as_ref().map(|a| a.status.lock().unwrap().clone()).unwrap_or_default();
                    let (icon, color) = if st.contains("running on") { (Icon::Check, LIVE) } else if st.contains("Loading") { (Icon::Info, MUTED) } else { (Icon::Warning, WARN) };
                    icon_label(ui, icon, &st, color);
                    let known = ai::natural_pitch(&self.ai_voice).is_some();
                    if known {
                        toggle(ui, &mut s.ai_auto, "Match pitch for me").on_hover_text("Listens to your voice and moves its pitch to where this voice sounds natural.");
                    }
                    if !(known && s.ai_auto) {
                        slider(ui, &mut s.ai_key, -24.0..=24.0, "Pitch (semitones)", "+12 when a man uses a woman's model, -12 the other way.");
                    }
                    note(ui, "Delay is about 0.3-0.5 s. Click the voice again, or pick a normal voice, to turn it off.");
                });
            }
        });
    }

    fn tune_page(&mut self, ui: &mut egui::Ui, s: &mut Shared) {
        page_title(ui, "Fine tune", &format!("Adjusting: {}", self.current(&s.p).0));
        egui::ScrollArea::vertical().show(ui, |ui| {
            card(ui, "Mix two voices", |ui| {
                let all = self.all_voices();
                let (mut a, mut b, mut t) = self.mix;
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 40.0) / 2.0;
                    egui::ComboBox::from_id_salt("mix_a").width(w).height(320.0).truncate().show_index(ui, &mut a, all.len(), |i| all[i].0.clone());
                    ui.label(RichText::new("+").color(MUTED));
                    egui::ComboBox::from_id_salt("mix_b").width(w).height(320.0).truncate().show_index(ui, &mut b, all.len(), |i| all[i].0.clone());
                });
                slider(ui, &mut t, 0.0..=1.0, "Mix", "Left = all of the first voice, right = all of the second.");
                if (a, b, t) != self.mix {
                    self.mix = (a, b, t);
                    s.p = dsp::blend(&all[a].1, &all[b].1, t);
                    self.base = s.p;
                    s.bypass = false;
                }
                note(ui, "Example: Woman + Robot at 30% = a woman with a slight robot edge. Save it below to keep it.");
            });
            let p = &mut s.p;
            ui.columns(2, |c| {
                card(&mut c[0], "Voice", |ui| {
                    slider(ui, &mut p.pitch, 0.5..=2.0, "Pitch", "How high or low you sound.");
                    slider(ui, &mut p.formant, 0.5..=1.8, "Voice size", "Throat size. Below 1 = bigger/deeper, above 1 = smaller. Move it with pitch for a realistic gender change.");
                    slider(ui, &mut p.wobble, 0.0..=0.1, "Wobble", "Shaky pitch, like an old or scared voice.");
                    slider(ui, &mut p.mix, 0.0..=1.0, "Strength", "Blend between your normal voice and the effect.");
                });
                card(&mut c[0], "Tone", |ui| {
                    log_slider(ui, &mut p.tone_hz, 80.0..=6000.0, "Tone Hz");
                    slider(ui, &mut p.tone_db, -12.0..=12.0, "Tone boost dB", "Boost or cut around Tone Hz. ~1500 Hz boost = nasal.");
                    log_slider(ui, &mut p.lowcut, 20.0..=1500.0, "Low cut Hz");
                    log_slider(ui, &mut p.highcut, 1000.0..=20000.0, "High cut Hz");
                });
                card(&mut c[1], "Effects", |ui| {
                    slider(ui, &mut p.robot, 0.0..=1.0, "Robot", "");
                    slider(ui, &mut p.robot_hz, 10.0..=200.0, "Robot speed", "");
                    slider(ui, &mut p.drive, 0.0..=100.0, "Distortion", "");
                    slider(ui, &mut p.chorus, 0.0..=1.0, "Chorus", "Sounds like several voices at once.");
                    slider(ui, &mut p.echo, 0.0..=0.8, "Echo", "");
                    slider(ui, &mut p.reverb, 0.0..=1.0, "Reverb", "Room sound.");
                    slider(ui, &mut p.room, 0.0..=1.0, "Room size", "");
                });
                card(&mut c[1], "Bad mic", |ui| {
                    slider(ui, &mut p.hold, 1.0..=16.0, "Low sample rate", "");
                    slider(ui, &mut p.bits, 0.0..=12.0, "Bit crush", "0 = off. Fewer bits = crunchier.");
                    slider(ui, &mut p.noise, 0.0..=0.05, "Hiss", "");
                    slider(ui, &mut p.dropout, 0.0..=1.0, "Dropouts", "Random cut-outs like a bad connection.");
                });
            });
            card(ui, "", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.new_name).hint_text("Name your voice").desired_width(200.0).margin(vec2(10.0, 7.0)));
                    let name = self.new_name.trim().to_string();
                    if ui.add_enabled_ui(!name.is_empty(), |ui| btn(ui, Some(Icon::Bookmark), "Save to My voices", Look::Primary(ACCENT))).inner.clicked() {
                        self.save_voice(name, s.p);
                        self.new_name.clear();
                    }
                    if btn(ui, Some(Icon::Play), "Hear on my clip", Look::Soft).on_hover_text("Plays your test recording with these settings").clicked() {
                        if self.links.lab.lock().unwrap().clip.is_empty() {
                            self.page = Page::Lab;
                            self.say("Record a test clip first");
                        } else {
                            self.play_clip(Some(&s.p));
                        }
                    }
                    if btn(ui, Some(Icon::Refresh), "Reset", Look::Ghost).clicked() {
                        s.p = PRESETS.get(s.preset).map_or(Params::default(), |x| x.2);
                    }
                });
            });
        });
    }

    fn mic_page(&mut self, ui: &mut egui::Ui, s: &mut Shared, live: bool, problems: &[Problem]) {
        page_title(ui, "My mic", "Clean up your real mic. These settings apply to every voice.");
        egui::ScrollArea::vertical().show(ui, |ui| {
            let st = *self.links.stats.lock().unwrap();
            ui.columns(2, |c| {
                card(&mut c[0], "Level", |ui| {
                    level_meter(ui, st.recent_db, live);
                    if live {
                        let (icon, text, color) = if st.recent_db > -6.0 {
                            (Icon::Warning, "Too loud: lower Mic boost.", WARN)
                        } else if st.recent_db > -30.0 {
                            (Icon::Check, "Good level", LIVE)
                        } else {
                            (Icon::Info, "Talk normally. If the bar stays orange, use Auto-tune.", MUTED)
                        };
                        icon_label(ui, icon, text, color);
                        note(ui, &if st.floor_db < -90.0 { "Background noise: silent".to_string() } else { format!("Background noise: {:.0} dB", st.floor_db) });
                    }
                });
                card(&mut c[1], "Auto-tune", |ui| {
                    if let Some(t) = self.autotune {
                        let f = t.elapsed().as_secs_f32() / AUTOTUNE_SECS;
                        bar(ui, f, 10.0, ACCENT);
                        note(ui, "Talk normally for 5 seconds…");
                        if f >= 1.0 {
                            self.finish_autotune(s);
                        }
                    } else {
                        if btn(ui, Some(Icon::Sparkle), "Auto-tune my mic", Look::Primary(ACCENT)).clicked() {
                            self.start_autotune();
                        }
                        note(ui, "Talk for 5 seconds; it sets Mic boost and the noise gate for you.");
                    }
                    if !self.autotune_msg.is_empty() {
                        ui.label(&self.autotune_msg);
                    }
                });
            });

            card(ui, "Sound style", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (name, m) in MIC_PRESETS {
                        let on = (m.lowcut, m.bass, m.presence, m.air, m.comp) == (s.mic.lowcut, s.mic.bass, s.mic.presence, s.mic.air, s.mic.comp);
                        if btn_sized(ui, None, name, Look::Chip(on), None, 13.0).clicked() {
                            s.mic = Mic { gain: s.mic.gain, gate_db: s.mic.gate_db, denoise: s.mic.denoise, voice_only: s.mic.voice_only, ..*m };
                        }
                    }
                });
            });

            ui.columns(2, |c| {
                card(&mut c[0], "Volume & noise", |ui| {
                    let mut on = s.mic.denoise > 0.0;
                    if toggle(ui, &mut on, "Noise cancel (AI)").on_hover_text("DeepFilterNet3 AI: removes fans, traffic, hum and dogs, and softens keys under your words. Adds 30 ms delay.").changed() {
                        s.mic.denoise = if on { 1.0 } else { 0.0 };
                    }
                    if on {
                        slider(ui, &mut s.mic.denoise, 0.05..=1.0, "Noise cancel", "Lower it if your voice sounds watery.");
                        toggle(ui, &mut s.mic.voice_only, "Only my voice").on_hover_text("Silent unless you talk: stops keyboard and mouse clicks completely. Turn off to let laughs, coughs, singing or instruments through.");
                    }
                    slider(ui, &mut s.mic.gain, 0.0..=8.0, "Mic boost", "Raise if your voice is quiet.");
                    slider(ui, &mut s.mic.gate_db, -80.0..=-20.0, "Noise gate dB", "Mutes background noise between words. -80 = off.");
                    log_slider(ui, &mut s.mic.lowcut, 20.0..=300.0, "Rumble cut Hz");
                    slider(ui, &mut s.mic.comp, 0.0..=1.0, "Compressor", "Evens out loud and quiet words.");
                });
                card(&mut c[1], "Tone (EQ)", |ui| {
                    slider(ui, &mut s.mic.bass, -12.0..=12.0, "Bass dB", "Warmth and body.");
                    slider(ui, &mut s.mic.presence, -12.0..=12.0, "Presence dB", "Clarity: makes words easier to understand.");
                    slider(ui, &mut s.mic.air, -12.0..=12.0, "Air dB", "Sparkle and crispness.");
                    if btn(ui, Some(Icon::Refresh), "Reset mic", Look::Ghost).clicked() {
                        s.mic = Mic { gain: s.mic.gain, gate_db: s.mic.gate_db, denoise: s.mic.denoise, voice_only: s.mic.voice_only, ..Mic::default() };
                    }
                });
            });
            for p in problems {
                self.problem_row(ui, s, p);
            }
        });
    }

    fn lab_page(&mut self, ui: &mut egui::Ui, s: &mut Shared, live: bool) {
        page_title(ui, "Test & record", "Record yourself once, then hear it back with any voice.");
        let (recording, secs, has_clip) = {
            let lab = self.links.lab.lock().unwrap();
            (lab.recording, lab.clip.len() as f32 / lab.sr.max(1) as f32, !lab.clip.is_empty())
        };
        if recording {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            card(ui, "", |ui| {
                step(ui, 1, "Record");
                ui.horizontal(|ui| {
                    let size = Some(vec2(140.0, 40.0));
                    if recording {
                        if btn_sized(ui, Some(Icon::Stop), "Stop", Look::Primary(DANGER), size, 14.0).clicked() {
                            self.links.lab.lock().unwrap().recording = false;
                        }
                    } else if btn_sized(ui, Some(Icon::Record), "Record", Look::Primary(ACCENT), size, 14.0).clicked() {
                        self.ensure_live();
                        let mut lab = self.links.lab.lock().unwrap();
                        lab.clip.clear();
                        lab.recording = true;
                    }
                    ui.vertical(|ui| {
                        ui.add_space(6.0);
                        bar(ui, secs / audio::MAX_CLIP_SECS as f32, 8.0, if recording { DANGER } else { ACCENT });
                        note(ui, &format!("{secs:.1} s / {} s", audio::MAX_CLIP_SECS));
                    });
                });
                note(ui, "Say a sentence or two in your normal voice. Records your cleaned-up mic, without voice effects.");
            });

            card(ui, "", |ui| {
                step(ui, 2, "Listen");
                ui.add_enabled_ui(has_clip && !recording, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if btn(ui, Some(Icon::Play), "With current voice", Look::Primary(ACCENT)).clicked() {
                            self.play_clip(Some(&s.p));
                        }
                        if btn(ui, Some(Icon::Play), "My real voice", Look::Soft).clicked() {
                            self.play_clip(None);
                        }
                        if btn(ui, Some(Icon::Stop), "Stop", Look::Ghost).clicked() {
                            self.player = None;
                        }
                    });
                    toggle(ui, &mut self.preview, "Preview voices on click (on the Voices page)");
                    note(ui, &format!("Plays on: {}", if self.monitor_on { name_of(&self.outputs, self.monitor_dev) } else { "your Windows default output".into() }));
                });
                if !has_clip {
                    note(ui, "Record something first.");
                }
            });

            card(ui, "", |ui| {
                step(ui, 3, "Save");
                ui.add_enabled_ui(has_clip && !recording, |ui| {
                    ui.horizontal(|ui| {
                        if btn(ui, Some(Icon::Download), "Save WAV with current voice", Look::Soft).clicked() {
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
                        if btn(ui, Some(Icon::Folder), "Open folder", Look::Ghost).clicked() {
                            let dir = system::recordings_dir();
                            let _ = std::fs::create_dir_all(&dir);
                            system::open(&dir.display().to_string());
                        }
                    });
                });
            });

            card(ui, "Hear yourself live", |ui| {
                let mut on = self.monitor_on;
                if toggle(ui, &mut on, "Play my changed voice in my headphones").changed() {
                    self.set_monitor(on);
                    if on && !live {
                        self.toggle();
                    }
                }
                if self.monitor_on {
                    slider(ui, &mut s.monitor, 0.0..=1.5, "Headphone volume", "");
                    note(ui, &format!("On: {}. Pick the device in Setup.", name_of(&self.outputs, self.monitor_dev)));
                }
            });
        });
    }

    fn device_combo(ui: &mut egui::Ui, id: &str, selected: &mut usize, list: &[String]) {
        egui::ComboBox::from_id_salt(id)
            .width(ui.available_width() - 50.0)
            .height(300.0)
            .truncate()
            .show_index(ui, selected, list.len(), |i| list[i].clone());
    }

    fn setup_page(&mut self, ui: &mut egui::Ui, s: &mut Shared, live: bool, problems: &[Problem]) {
        if self.setup_done {
            page_title(ui, "Setup", "Devices, virtual cable and app options.");
        } else {
            page_title(ui, "Welcome", "Three quick steps and you're talking in a new voice.");
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for p in problems {
                self.problem_row(ui, s, p);
            }
            if self.setup_done && problems.is_empty() {
                icon_label(ui, Icon::Check, "Everything looks good.", LIVE);
                ui.add_space(4.0);
            }
            card(ui, "", |ui| {
                step(ui, 1, "Your microphone");
                ui.add_enabled_ui(!live, |ui| Self::device_combo(ui, "in", &mut self.input, &self.inputs));
                let st = *self.links.stats.lock().unwrap();
                level_meter(ui, st.recent_db, live);
                ui.horizontal(|ui| {
                    if btn(ui, Some(Icon::Sparkle), "Auto-tune my mic", Look::Soft).clicked() {
                        self.start_autotune();
                    }
                    note(ui, "More mic settings in My mic.");
                });
            });

            card(ui, "", |ui| {
                step(ui, 2, "Where should your new voice go?");
                ui.add_enabled_ui(!live, |ui| {
                    ui.horizontal(|ui| {
                        Self::device_combo(ui, "out", &mut self.output, &self.outputs);
                        if btn(ui, Some(Icon::Refresh), "", Look::Soft).on_hover_text("Reload devices").clicked() {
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
                        if ui.add_enabled_ui(!live, |ui| btn(ui, Some(Icon::Gamepad), "Send my voice to Discord / games", Look::Primary(ACCENT))).inner.clicked() {
                            self.output = i;
                            self.monitor_on = true;
                        }
                        note(ui, "Virtual cable found. Click above and leave Discord and games on their \"Default\" mic.");
                    }
                    (Some(_), _) => {
                        let on = self.engine.as_ref().is_some_and(|e| e.default_mic.is_some());
                        icon_label(ui, Icon::Check, if on { "Your changed voice is the Windows default mic right now." } else { "Sending to the virtual cable." }, LIVE);
                        ui.add_enabled_ui(!live, |ui| toggle(ui, &mut self.as_mic, "Work as my normal mic")).inner.on_hover_text("While the voice is on, Windows' default mic is the changed voice. Your real mic comes back when you stop or close the app.");
                        note(ui, if self.as_mic {
                            "Leave the input device on \"Default\" in Discord and games: nothing to change. Start the voice before the game."
                        } else {
                            "In Discord / your game: Settings → Voice → Input device → \"CABLE Output\"."
                        });
                        note(ui, "Discord's own noise suppression (Krisp) can chew up changed voices: turn it off there, this app has its own.");
                    }
                    (None, Cable::Finished(Ok(()))) => {
                        icon_label(ui, Icon::Check, "Virtual cable installed. Press reload. If it doesn't show up, restart your PC.", LIVE);
                    }
                    (None, _) => {
                        if let Cable::Finished(Err(e)) = &cable {
                            icon_label(ui, Icon::Warning, e, WARN);
                        }
                        if btn(ui, Some(Icon::Download), "Install virtual cable (one click)", Look::Primary(ACCENT)).clicked() {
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

            card(ui, "", |ui| {
                step(ui, 3, "Hear yourself");
                ui.add_enabled_ui(!live, |ui| {
                    toggle(ui, &mut self.monitor_on, "Also play my voice in my headphones");
                    if self.monitor_on {
                        Self::device_combo(ui, "mon", &mut self.monitor_dev, &self.outputs);
                    }
                });
                if self.monitor_on {
                    slider(ui, &mut s.monitor, 0.0..=1.5, "Headphone volume", "");
                }
            });
            if live {
                note(ui, "Stop the voice to change devices.");
            }

            card(ui, "App", |ui| {
                toggle(ui, &mut self.auto_start, "Turn voice on when the app opens");
                if toggle(ui, &mut self.startup, "Open with Windows").changed() {
                    system::set_startup(self.startup);
                }
                if self.hotkeys.is_some() {
                    note(ui, "Hotkeys (work in games too): Ctrl+Alt+V effect on/off · Ctrl+Alt+← / → previous / next voice · Ctrl+Alt+1…9 your saved voices");
                }
                ui.horizontal(|ui| {
                    if btn(ui, Some(Icon::Speaker), "Windows sound settings", Look::Soft).clicked() {
                        system::open("ms-settings:sound");
                    }
                    if btn(ui, Some(Icon::Lock), "Mic privacy settings", Look::Soft).clicked() {
                        system::open("ms-settings:privacy-microphone");
                    }
                });
            });

            if !self.setup_done && btn_sized(ui, Some(Icon::Check), "Done, pick a voice", Look::Primary(LIVE), Some(vec2(ui.available_width(), 44.0)), 15.0).clicked() {
                self.setup_done = true;
                self.page = Page::Voices;
                self.ensure_live();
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
        if self.links.ai.lock().unwrap().is_none() {
            self.ai_voice.clear(); // a hotkey switched to a normal voice
        }
        // Unplugged mic or PC back from sleep: reconnect, at most every 10 s.
        let stalled = self.links.stats.lock().unwrap().last.is_some_and(|t| t.elapsed() > Duration::from_secs(2));
        if live && stalled && self.live_since.elapsed() > Duration::from_secs(10) {
            self.reload_devices();
            self.restart();
        }
        // Edit a copy so the audio thread never waits on the UI.
        let orig = *self.links.shared.lock().unwrap();
        let mut s = orig;
        for (i, f) in s.favs.iter_mut().enumerate() {
            *f = self.custom.get(i).map(|x| x.1);
        }
        let problems = health::diagnose(&self.facts(&s));

        egui::Panel::left("side")
            .exact_size(240.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(SIDE).stroke(Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::symmetric(14, 16)))
            .show(ui, |ui| self.sidebar(ui, &mut s, live, &problems));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(24, 20)))
            .show(ui, |ui| {
                self.banners(ui, &mut s, &problems);
                match self.page {
                    Page::Voices => self.voices_page(ui, &mut s),
                    Page::Ai => self.ai_page(ui, &mut s),
                    Page::Tune => self.tune_page(ui, &mut s),
                    Page::Mic => self.mic_page(ui, &mut s, live, &problems),
                    Page::Lab => self.lab_page(ui, &mut s, live),
                    Page::Setup => self.setup_page(ui, &mut s, live, &problems),
                }
            });

        if let Some((msg, at)) = &self.toast {
            if at.elapsed() < Duration::from_secs(4) {
                egui::Area::new(egui::Id::unique("toast")).anchor(egui::Align2::RIGHT_BOTTOM, vec2(-20.0, -20.0)).show(ui.ctx(), |ui| {
                    egui::Frame::new().fill(SOFT).stroke(Stroke::new(1.0, BORDER)).corner_radius(12).inner_margin(12).show(ui, |ui| {
                        icon_label(ui, Icon::Check, msg, LIVE);
                    });
                });
                ui.ctx().request_repaint_after(Duration::from_millis(500));
            }
        }

        // Picking a normal voice turns the AI voice off.
        if s.p != orig.p && !self.ai_voice.is_empty() {
            self.set_ai(None);
        }
        let dropped: Vec<_> = ui.ctx().input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            self.add_ai_files(&dropped, ui.ctx());
        }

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
            base: Some(self.base),
            ai_voice: self.ai_voice.clone(),
            ai_key: s.ai_key,
            ai_auto: s.ai_auto,
            as_mic: self.as_mic,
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
            .with_min_inner_size([760.0, 640.0])
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("bundled icon")),
        ..Default::default()
    };
    let r = eframe::run_native("Voice Changer", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))));
    update::relaunch_if_updated();
    r
}
