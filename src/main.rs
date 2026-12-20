#![windows_subsystem = "windows"]
// cpal (WASAPI) for audio, egui for UI. Skipped: lock-free ring buffer, sample-format conversion, monitor output.
mod dsp;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use dsp::{Effects, Params, PRESETS};
use eframe::egui;
use std::collections::VecDeque;
use std::error::Error;
use std::sync::{Arc, Mutex};

struct App {
    params: Arc<Mutex<Params>>,
    inputs: Vec<String>,
    outputs: Vec<String>,
    input: usize,
    output: usize,
    streams: Option<(cpal::Stream, cpal::Stream)>,
    error: Arc<Mutex<String>>,
}

fn names(devs: impl Iterator<Item = cpal::Device>) -> Vec<String> {
    devs.map(|d| d.description().map(|x| x.name().to_string()).unwrap_or_else(|_| "?".into())).collect()
}

impl App {
    fn new() -> Self {
        let host = cpal::default_host();
        let inputs = host.input_devices().map(names).unwrap_or_default();
        let outputs = host.output_devices().map(names).unwrap_or_default();
        let find = |list: &[String], d: Option<cpal::Device>| {
            d.and_then(|d| d.description().ok()).and_then(|n| list.iter().position(|x| x == n.name())).unwrap_or(0)
        };
        Self {
            input: find(&inputs, host.default_input_device()),
            output: find(&outputs, host.default_output_device()),
            inputs, outputs,
            params: Arc::new(Mutex::new(PRESETS[0].1)),
            streams: None,
            error: Default::default(),
        }
    }

    fn start(&mut self) -> Result<(), Box<dyn Error>> {
        let host = cpal::default_host();
        let inp = host.input_devices()?.nth(self.input).ok_or("microphone not found")?;
        let out = host.output_devices()?.nth(self.output).ok_or("output not found")?;
        // shortcut: assumes f32 samples (WASAPI shared mode default); add conversion if a device rejects it.
        let ic: cpal::StreamConfig = inp.default_input_config()?.into();
        let oc: cpal::StreamConfig = out.default_output_config()?.into();
        let (in_ch, out_ch) = (ic.channels as usize, oc.channels as usize);
        let max_queue = ic.sample_rate as usize / 20; // cap latency at 50 ms
        let step = ic.sample_rate as f64 / oc.sample_rate as f64;

        let queue = Arc::new(Mutex::new(VecDeque::<f32>::new()));
        let (q, params) = (queue.clone(), self.params.clone());
        let mut fx = Effects::new(ic.sample_rate as f32);
        let err = |e: Arc<Mutex<String>>| move |x: cpal::Error| *e.lock().unwrap() = x.to_string();

        let istream = inp.build_input_stream(
            ic,
            move |data: &[f32], _: &_| {
                let p = *params.lock().unwrap();
                let mut q = q.lock().unwrap();
                for frame in data.chunks(in_ch) {
                    q.push_back(fx.process(frame.iter().sum::<f32>() / in_ch as f32, &p));
                }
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
                            while pos >= 1.0 { q.pop_front(); pos -= 1.0; }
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

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("Voice Changer");
            ui.add_enabled_ui(self.streams.is_none(), |ui| {
                egui::ComboBox::from_label("Microphone")
                    .width(280.0)
                    .show_index(ui, &mut self.input, self.inputs.len(), |i| self.inputs[i].clone());
                egui::ComboBox::from_label("Output")
                    .width(280.0)
                    .show_index(ui, &mut self.output, self.outputs.len(), |i| self.outputs[i].clone());
            });
            if self.streams.is_none() {
                if ui.button("▶ Start").clicked() {
                    self.error.lock().unwrap().clear();
                    if let Err(e) = self.start() { *self.error.lock().unwrap() = e.to_string(); }
                }
            } else if ui.button("■ Stop").clicked() {
                self.streams = None;
            }
            let e = self.error.lock().unwrap().clone();
            if !e.is_empty() { ui.colored_label(egui::Color32::RED, e); }

            ui.separator();
            let mut p = *self.params.lock().unwrap(); // edit a copy so the audio thread never waits on the UI
            ui.horizontal_wrapped(|ui| {
                for (name, preset) in PRESETS {
                    if ui.selectable_label(p == preset, name).clicked() { p = preset; }
                }
            });
            ui.add(egui::Slider::new(&mut p.pitch, 0.5..=2.0).text("Pitch"));
            ui.add(egui::Slider::new(&mut p.robot, 0.0..=1.0).text("Robot"));
            ui.add(egui::Slider::new(&mut p.robot_hz, 10.0..=200.0).text("Robot Hz"));
            ui.add(egui::Slider::new(&mut p.echo, 0.0..=0.8).text("Echo"));
            ui.add(egui::Slider::new(&mut p.drive, 0.0..=100.0).text("Drive"));
            ui.add(egui::Slider::new(&mut p.lowcut, 20.0..=1500.0).logarithmic(true).text("Low cut Hz"));
            ui.add(egui::Slider::new(&mut p.highcut, 1000.0..=20000.0).logarithmic(true).text("High cut Hz"));
            *self.params.lock().unwrap() = p;

            ui.separator();
            ui.small("Discord/games: install VB-Audio Virtual Cable, set Output to \"CABLE Input\", \
                      then pick \"CABLE Output\" as the mic in the other app. Use headphones to avoid feedback.");
        });
    }
}

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([440.0, 460.0]),
        ..Default::default()
    };
    eframe::run_native("Voice Changer", opts, Box::new(|_| Ok(Box::new(App::new()))))
}
