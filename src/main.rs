#![windows_subsystem = "windows"]
// cpal (WASAPI) for audio, egui for UI. Skipped: lock-free ring buffer, sample-format conversion, monitor output.
mod dsp;
mod update;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use dsp::{Effects, Params, PRESETS};
use eframe::egui::{self, Color32, RichText};
use std::collections::VecDeque;
use std::error::Error;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use update::Release;

const ACCENT: Color32 = Color32::from_rgb(139, 92, 246);
const LIVE: Color32 = Color32::from_rgb(34, 197, 94);
const CABLE: &str = "CABLE Input";
const GROUPS: [&str; 4] = ["Realistic", "Fun", "Bad mic", "Characters"];

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Saved {
    input: String,
    output: String,
    params: Params,
    auto_start: bool,
}

#[derive(Clone)]
enum Update {
    Checking,
    UpToDate,
    Failed(String),
    Available(Release),
    Installing,
}

struct App {
    params: Arc<Mutex<Params>>,
    level: Arc<AtomicU32>,
    inputs: Vec<String>,
    outputs: Vec<String>,
    input: usize,
    output: usize,
    streams: Option<(cpal::Stream, cpal::Stream)>,
    error: Arc<Mutex<String>>,
    auto_start: bool,
    update: Arc<Mutex<Update>>,
    tab: &'static str,
}

fn device_name(d: &cpal::Device) -> String {
    d.description().map(|x| x.name().to_string()).unwrap_or_else(|_| "?".into())
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        style(&cc.egui_ctx);
        update::cleanup_old();
        let saved: Saved = cc.storage.and_then(|s| eframe::get_value(s, eframe::APP_KEY)).unwrap_or_default();
        let mut app = Self {
            params: Arc::new(Mutex::new(saved.params)),
            level: Default::default(),
            inputs: vec![],
            outputs: vec![],
            input: 0,
            output: 0,
            streams: None,
            error: Default::default(),
            auto_start: saved.auto_start,
            update: Arc::new(Mutex::new(Update::Checking)),
            tab: PRESETS.iter().find(|x| x.2 == saved.params).map_or(GROUPS[0], |x| x.0),
        };
        app.refresh(&saved.input, &saved.output);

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

    /// Reload device lists, keeping the named devices selected if still present, else the system defaults.
    fn refresh(&mut self, input: &str, output: &str) {
        let host = cpal::default_host();
        self.inputs = host.input_devices().map(|it| it.map(|d| device_name(&d)).collect()).unwrap_or_default();
        self.outputs = host.output_devices().map(|it| it.map(|d| device_name(&d)).collect()).unwrap_or_default();
        let pick = |names: &[String], want: &str, def: Option<cpal::Device>| {
            let def = def.map(|d| device_name(&d)).unwrap_or_default();
            names.iter().position(|n| n == want).or_else(|| names.iter().position(|n| *n == def)).unwrap_or(0)
        };
        self.input = pick(&self.inputs, input, host.default_input_device());
        self.output = pick(&self.outputs, output, host.default_output_device());
    }

    fn name(list: &[String], i: usize) -> String {
        list.get(i).cloned().unwrap_or_default()
    }

    fn toggle(&mut self) {
        self.error.lock().unwrap().clear();
        if self.streams.take().is_none() {
            if let Err(e) = self.start() {
                *self.error.lock().unwrap() = e.to_string();
            }
        }
        self.level.store(0, Ordering::Relaxed);
    }

    fn start(&mut self) -> Result<(), Box<dyn Error>> {
        let host = cpal::default_host();
        let inp = host.input_devices()?.nth(self.input).ok_or("Microphone not found. Press ↻.")?;
        let out = host.output_devices()?.nth(self.output).ok_or("Output not found. Press ↻.")?;
        // shortcut: assumes f32 samples (WASAPI shared mode default); add conversion if a device rejects it.
        let ic: cpal::StreamConfig = inp.default_input_config()?.into();
        let oc: cpal::StreamConfig = out.default_output_config()?.into();
        let (in_ch, out_ch) = (ic.channels as usize, oc.channels as usize);
        let max_queue = ic.sample_rate as usize / 20; // cap latency at 50 ms
        let step = ic.sample_rate as f64 / oc.sample_rate as f64;

        let queue = Arc::new(Mutex::new(VecDeque::<f32>::new()));
        let (q, params, level) = (queue.clone(), self.params.clone(), self.level.clone());
        let mut fx = Effects::new(ic.sample_rate as f32);
        let err = |e: Arc<Mutex<String>>| move |x: cpal::Error| *e.lock().unwrap() = x.to_string();

        let istream = inp.build_input_stream(
            ic,
            move |data: &[f32], _: &_| {
                let p = *params.lock().unwrap();
                let mut q = q.lock().unwrap();
                let mut peak = 0f32;
                for frame in data.chunks(in_ch) {
                    let y = fx.process(frame.iter().sum::<f32>() / in_ch as f32, &p);
                    peak = peak.max(y.abs());
                    q.push_back(y);
                }
                level.store(peak.to_bits(), Ordering::Relaxed);
                let excess = q.len().saturating_sub(max_queue);
                q.drain(..excess);
            },
            err(self.error.clone()),
            None,
        )?;

        let mut pos = 0.0f64;
        let ostream = out.build_output_stream(
            oc,
            move |data: &mut [f32], _: &_| {
                let mut q = queue.lock().unwrap();
                for frame in data.chunks_mut(out_ch) {
                    // Linear resample in case mic and output run at different rates.
                    let s = match (q.front(), q.get(1)) {
                        (Some(&a), Some(&b)) => {
                            let s = a + (b - a) * pos as f32;
                            pos += step;
                            while pos >= 1.0 {
                                q.pop_front();
                                pos -= 1.0;
                            }
                            s
                        }
                        _ => 0.0,
                    };
                    frame.fill(s);
                }
            },
            err(self.error.clone()),
            None,
        )?;
        istream.play()?;
        ostream.play()?;
        self.streams = Some((istream, ostream));
        Ok(())
    }
}

fn style(ctx: &egui::Context) {
    ctx.set_visuals(egui::Visuals::dark());
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(10.0, 6.0);
        s.spacing.slider_width = 220.0;
        s.visuals.selection.bg_fill = ACCENT;
        s.visuals.hyperlink_color = Color32::from_rgb(167, 139, 250);
        s.visuals.panel_fill = Color32::from_rgb(18, 18, 24);
        for (t, f) in s.text_styles.iter_mut() {
            f.size = match t {
                egui::TextStyle::Heading => 24.0,
                egui::TextStyle::Small => 12.0,
                _ => 15.0,
            };
        }
    });
}

fn card<R>(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(Color32::from_rgb(28, 28, 38))
        .corner_radius(10)
        .inner_margin(14)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).strong().color(Color32::GRAY));
            body(ui)
        })
        .inner
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let live = self.streams.is_some();
        if live {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        }
        let upd = self.update.lock().unwrap().clone();

        egui::CentralPanel::default().show(ui, |ui| egui::ScrollArea::vertical().show(ui, |ui| {
            if let Update::Available(r) = &upd {
                egui::Frame::new().fill(ACCENT).corner_radius(8).inner_margin(10).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("✨ Version {} is available", r.version)).color(Color32::WHITE).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Update now").clicked() {
                                self.streams = None;
                                *self.update.lock().unwrap() = Update::Installing;
                                let (r, state, ctx) = (r.clone(), self.update.clone(), ui.ctx().clone());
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
            }

            ui.horizontal(|ui| {
                ui.heading("🎙 Voice Changer");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if live {
                        ui.label(RichText::new("● LIVE").color(LIVE).strong());
                    } else {
                        ui.label(RichText::new("○ Off").color(Color32::GRAY));
                    }
                });
            });

            card(ui, "DEVICES", |ui| {
                ui.add_enabled_ui(!live, |ui| {
                    let w = ui.available_width() - 44.0;
                    ui.label("🎤 Microphone");
                    ui.scope(|ui| {
                        ui.set_max_width(w);
                        egui::ComboBox::from_id_salt("in")
                            .width(w)
                            .truncate()
                            .show_index(ui, &mut self.input, self.inputs.len(), |i| self.inputs[i].clone());
                    });
                    ui.label("🔊 Output");
                    ui.horizontal(|ui| {
                        ui.scope(|ui| {
                            ui.set_max_width(w);
                            egui::ComboBox::from_id_salt("out")
                                .width(w)
                                .truncate()
                                .show_index(ui, &mut self.output, self.outputs.len(), |i| self.outputs[i].clone());
                        });
                        if ui.button("↻").on_hover_text("Reload devices").clicked() {
                            let (i, o) = (Self::name(&self.inputs, self.input), Self::name(&self.outputs, self.output));
                            self.refresh(&i, &o);
                        }
                    });
                    match self.outputs.iter().position(|n| n.contains(CABLE)) {
                        Some(i) if i != self.output => {
                            if ui.button("🎮 Use in Discord / games (send to VB-Cable)").clicked() {
                                self.output = i;
                            }
                        }
                        Some(_) => {
                            ui.small("✔ Sending to VB-Cable. In Discord/game, choose \"CABLE Output\" as your microphone.");
                        }
                        None => {
                            ui.horizontal_wrapped(|ui| {
                                ui.small("Want it in Discord or games? Install");
                                ui.hyperlink_to(RichText::new("VB-Audio Virtual Cable").small(), "https://vb-audio.com/Cable/");
                                ui.small("(free), restart your PC, then press ↻.");
                            });
                        }
                    }
                });
            });

            let (text, fill) = if live { ("■  Stop", Color32::from_rgb(220, 38, 38)) } else { ("▶  Start", ACCENT) };
            let btn = egui::Button::new(RichText::new(text).size(18.0).strong().color(Color32::WHITE)).fill(fill).corner_radius(10);
            if ui.add_sized([ui.available_width(), 46.0], btn).clicked() {
                self.toggle();
            }
            let peak = f32::from_bits(self.level.load(Ordering::Relaxed));
            ui.add(egui::ProgressBar::new(peak.sqrt().min(1.0)).desired_height(6.0).fill(LIVE));
            let e = self.error.lock().unwrap().clone();
            if !e.is_empty() {
                ui.colored_label(Color32::from_rgb(248, 113, 113), format!("⚠ {e}"));
            }

            let mut p = *self.params.lock().unwrap(); // edit a copy so the audio thread never waits on the UI
            card(ui, "VOICE", |ui| {
                ui.horizontal(|ui| {
                    for g in GROUPS {
                        ui.selectable_value(&mut self.tab, g, RichText::new(g).strong());
                    }
                });
                let w = (ui.available_width() - 3.0 * 8.0) / 4.0;
                egui::Grid::new("presets").spacing([8.0, 8.0]).show(ui, |ui| {
                    for (i, (_, name, preset)) in PRESETS.iter().filter(|x| x.0 == self.tab).enumerate() {
                        let (emoji, label) = name.split_once(' ').unwrap();
                        let b = egui::Button::new(RichText::new(format!("{emoji}\n{label}")).size(14.0))
                            .selected(p == *preset)
                            .corner_radius(8);
                        if ui.add_sized([w, 54.0], b).clicked() {
                            p = *preset;
                        }
                        if i % 4 == 3 {
                            ui.end_row();
                        }
                    }
                });
                egui::CollapsingHeader::new("🎚 Fine tune").show(ui, |ui| {
                    ui.add(egui::Slider::new(&mut p.pitch, 0.5..=2.0).text("Pitch"));
                    ui.add(egui::Slider::new(&mut p.formant, 0.5..=1.8).text("Voice size (formant)"))
                        .on_hover_text("Below 1 = bigger/deeper throat, above 1 = smaller. Move with pitch for realistic gender change.");
                    ui.add(egui::Slider::new(&mut p.robot, 0.0..=1.0).text("Robot"));
                    ui.add(egui::Slider::new(&mut p.robot_hz, 10.0..=200.0).text("Robot speed"));
                    ui.add(egui::Slider::new(&mut p.echo, 0.0..=0.8).text("Echo"));
                    ui.add(egui::Slider::new(&mut p.drive, 0.0..=100.0).text("Distortion"));
                    ui.add(egui::Slider::new(&mut p.lowcut, 20.0..=1500.0).logarithmic(true).text("Low cut Hz"));
                    ui.add(egui::Slider::new(&mut p.highcut, 1000.0..=20000.0).logarithmic(true).text("High cut Hz"));
                    ui.add(egui::Slider::new(&mut p.tone_hz, 80.0..=6000.0).logarithmic(true).text("Tone Hz"));
                    ui.add(egui::Slider::new(&mut p.tone_db, -12.0..=12.0).text("Tone boost dB"));
                    ui.add(egui::Slider::new(&mut p.wobble, 0.0..=0.1).text("Wobble"));
                    ui.add(egui::Slider::new(&mut p.hold, 1.0..=16.0).text("Low sample rate"));
                    ui.add(egui::Slider::new(&mut p.bits, 0.0..=12.0).text("Bit crush (0 = off)"));
                    ui.add(egui::Slider::new(&mut p.noise, 0.0..=0.05).text("Hiss"));
                    ui.add(egui::Slider::new(&mut p.dropout, 0.0..=1.0).text("Dropouts"));
                });
            });
            *self.params.lock().unwrap() = p;

            ui.horizontal(|ui| {
                ui.checkbox(&mut self.auto_start, "Start when app opens");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let status = match &upd {
                        Update::Checking => "checking for updates…".into(),
                        Update::UpToDate => "up to date".into(),
                        Update::Failed(e) => e.clone(),
                        Update::Available(r) => format!("v{} available", r.version),
                        Update::Installing => "updating…".into(),
                    };
                    ui.small(format!("v{} · {status}", env!("CARGO_PKG_VERSION")));
                });
            });
            ui.small("Tip: use headphones so the speakers don't feed back into the mic.");
        }));
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let saved = Saved {
            input: Self::name(&self.inputs, self.input),
            output: Self::name(&self.outputs, self.output),
            params: *self.params.lock().unwrap(),
            auto_start: self.auto_start,
        };
        eframe::set_value(storage, eframe::APP_KEY, &saved);
    }
}

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([480.0, 720.0]).with_min_inner_size([420.0, 480.0]),
        ..Default::default()
    };
    let r = eframe::run_native("Voice Changer", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))));
    update::relaunch_if_updated();
    r
}
