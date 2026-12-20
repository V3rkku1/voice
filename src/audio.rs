// Mic -> gate -> effects -> main output (+ optional "hear myself" monitor output).
// Skipped: lock-free ring buffer, sample-format conversion (WASAPI shared mode is f32).
use crate::dsp::{Effects, Gate, Params};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::error::Error;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// Live settings the UI and hotkeys change while audio runs.
#[derive(Clone, Copy, PartialEq)]
pub struct Shared {
    pub p: Params,
    pub preset: usize,
    pub gain: f32,
    pub volume: f32,
    pub gate_db: f32,
    pub bypass: bool,
    pub monitor: f32, // monitor volume; only used when a monitor device is open
}

type Queue = Arc<Mutex<VecDeque<f32>>>;

pub fn device_name(d: &cpal::Device) -> String {
    d.description().map(|x| x.name().to_string()).unwrap_or_else(|_| "?".into())
}

pub fn inputs() -> Vec<String> {
    cpal::default_host().input_devices().map(|it| it.map(|d| device_name(&d)).collect()).unwrap_or_default()
}

pub fn outputs() -> Vec<String> {
    cpal::default_host().output_devices().map(|it| it.map(|d| device_name(&d)).collect()).unwrap_or_default()
}

pub fn default_input() -> String {
    cpal::default_host().default_input_device().map(|d| device_name(&d)).unwrap_or_default()
}

pub fn default_output() -> String {
    cpal::default_host().default_output_device().map(|d| device_name(&d)).unwrap_or_default()
}

pub struct Engine {
    _streams: Vec<cpal::Stream>,
}

pub fn start(
    input: usize,
    output: usize,
    monitor: Option<usize>,
    shared: Arc<Mutex<Shared>>,
    level: Arc<AtomicU32>,
    error: Arc<Mutex<String>>,
) -> Result<Engine, Box<dyn Error>> {
    let host = cpal::default_host();
    let inp = host.input_devices()?.nth(input).ok_or("Microphone not found. Press ↻.")?;
    let ic: cpal::StreamConfig = inp.default_input_config()?.into();
    let (in_ch, sr) = (ic.channels as usize, ic.sample_rate);
    let max_queue = sr as usize / 20; // cap latency at 50 ms

    let main_q: Queue = Default::default();
    let mon_q: Option<Queue> = monitor.filter(|&m| m != output).map(|_| Default::default());
    let mut streams = vec![open_output(output, main_q.clone(), sr, &error)?];
    if let (Some(m), Some(q)) = (monitor, &mon_q) {
        streams.push(open_output(m, q.clone(), sr, &error)?);
    }

    let mut fx = Effects::new(sr as f32);
    let mut gate = Gate::default();
    let err = error.clone();
    let push = move |q: &Queue, y: f32| {
        let mut q = q.lock().unwrap();
        q.push_back(y);
        if q.len() > max_queue {
            q.pop_front();
        }
    };
    let istream = inp.build_input_stream(
        ic,
        move |data: &[f32], _: &_| {
            let s = *shared.lock().unwrap();
            let threshold = if s.gate_db <= -80.0 { 0.0 } else { 10f32.powf(s.gate_db / 20.0) };
            let mut peak = 0f32;
            for frame in data.chunks(in_ch) {
                let x = gate.run(frame.iter().sum::<f32>() / in_ch as f32 * s.gain, threshold, sr as f32);
                let y = if s.bypass { x } else { fx.process(x, &s.p) };
                peak = peak.max(y.abs());
                push(&main_q, y * s.volume);
                if let Some(q) = &mon_q {
                    push(q, y * s.monitor);
                }
            }
            level.store(peak.to_bits(), Ordering::Relaxed);
        },
        move |e| *err.lock().unwrap() = e.to_string(),
        None,
    )?;
    istream.play()?;
    streams.push(istream);
    Ok(Engine { _streams: streams })
}

fn open_output(index: usize, q: Queue, in_rate: u32, error: &Arc<Mutex<String>>) -> Result<cpal::Stream, Box<dyn Error>> {
    let out = cpal::default_host().output_devices()?.nth(index).ok_or("Output not found. Press ↻.")?;
    let oc: cpal::StreamConfig = out.default_output_config()?.into();
    let (ch, step) = (oc.channels as usize, in_rate as f64 / oc.sample_rate as f64);
    let mut pos = 0.0f64;
    let err = error.clone();
    let stream = out.build_output_stream(
        oc,
        move |data: &mut [f32], _: &_| {
            let mut q = q.lock().unwrap();
            for frame in data.chunks_mut(ch) {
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
        move |e| *err.lock().unwrap() = e.to_string(),
        None,
    )?;
    stream.play()?;
    Ok(stream)
}
