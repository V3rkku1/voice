// Mic -> clean-up -> effects -> limiter -> main output (+ optional "hear myself" monitor output).
// Skipped: lock-free ring buffer, sample-format conversion (WASAPI shared mode is f32).
use crate::dsp::{Effects, Mic, MicChain, Params, limit};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::error::Error;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Live settings the UI and hotkeys change while audio runs.
#[derive(Clone, Copy, PartialEq)]
pub struct Shared {
    pub p: Params,
    pub preset: usize,
    pub mic: Mic,
    pub volume: f32,
    pub bypass: bool,
    pub monitor: f32, // monitor volume; only used when a monitor device is open
    pub favs: [Option<Params>; 9],
    pub ai_key: f32, // AI voice pitch shift, semitones
    pub ai_auto: bool, // match your pitch to the AI voice instead
}

/// Levels measured on the audio thread, read by the UI for meters and problem detection.
#[derive(Clone, Copy)]
pub struct Stats {
    pub last: Option<Instant>,
    pub level_db: f32,
    pub recent_db: f32,
    pub floor_db: f32,
    pub clips: f32,
    pub min_raw_db: f32, // since reset: for auto-tune, before mic boost
    pub max_raw_db: f32,
    pub talk_db: f32,      // loudest speech lately, after boost but before gate/noise cancel: decays slowly
    pub raw_floor_db: f32, // background noise at the same point
    pub speech: (f64, f64), // since reset: summed power and count of samples heard while you talked, before mic boost
}

impl Default for Stats {
    fn default() -> Self {
        Self { last: None, level_db: -100.0, recent_db: -100.0, floor_db: -60.0, clips: 0.0, min_raw_db: 0.0, max_raw_db: -100.0, talk_db: -100.0, raw_floor_db: -60.0, speech: (0.0, 0.0) }
    }
}

/// Test clip recorder (clean mic sound, before voice effects).
#[derive(Default)]
pub struct Lab {
    pub recording: bool,
    pub clip: Vec<f32>,
    pub sr: u32,
}

pub const MAX_CLIP_SECS: usize = 15;

type Queue = Arc<Mutex<VecDeque<f32>>>;

pub fn device_name(d: &cpal::Device) -> String {
    d.description().map(|x| x.name().to_string()).unwrap_or_else(|_| "?".into())
}

/// First entry of every device list: follows whatever Windows uses as default.
pub const SYSTEM_DEFAULT: &str = "System default";

fn names<I: Iterator<Item = cpal::Device>, E>(devs: Result<I, E>) -> Vec<String> {
    std::iter::once(SYSTEM_DEFAULT.to_string()).chain(devs.into_iter().flatten().map(|d| device_name(&d))).collect()
}

pub fn inputs() -> Vec<String> {
    names(cpal::default_host().input_devices())
}

pub fn outputs() -> Vec<String> {
    names(cpal::default_host().output_devices())
}

fn is_device(d: &cpal::Device, id: &Option<String>) -> bool {
    id.is_some() && d.id().ok().map(|i| i.id().to_string()) == *id
}

/// `pin`: a fixed device even for "System default", because that one follows Windows and Windows is about to point at the cable.
/// Never the cable itself (its installer likes to make itself the default): the app would hear only its own output.
fn input_device(name: &str, pin: bool) -> Result<cpal::Device, Box<dyn Error>> {
    let host = cpal::default_host();
    if name == SYSTEM_DEFAULT {
        let id = crate::system::default_device(true, 0);
        let all: Vec<_> = host.input_devices()?.collect();
        let default = all.iter().position(|d| is_device(d, &id));
        let cable = |i: usize| crate::health::is_cable_mic(&device_name(&all[i]));
        if default.is_some_and(|i| pin || cable(i)) {
            if let Some(i) = default.filter(|&i| !cable(i)).or_else(|| (0..all.len()).find(|&i| !cable(i))) {
                return Ok(all[i].clone());
            }
        }
    }
    let found = if name == SYSTEM_DEFAULT { host.default_input_device() } else { host.input_devices()?.find(|d| device_name(d) == name) };
    Ok(found.ok_or("Microphone not found. Press ↻ in Setup.")?)
}

fn output_device(name: &str) -> Result<cpal::Device, Box<dyn Error>> {
    let host = cpal::default_host();
    let found = if name == SYSTEM_DEFAULT { host.default_output_device() } else { host.output_devices()?.find(|d| device_name(d) == name) };
    Ok(found.ok_or("Output not found. Press ↻ in Setup.")?)
}

/// Where you listen: like output_device, but "System default" is never the cable (your voice would go to Discord twice).
fn listen_device(name: &str) -> Result<cpal::Device, Box<dyn Error>> {
    if name == SYSTEM_DEFAULT {
        let id = crate::system::default_device(false, 0);
        let cable = |d: &cpal::Device| crate::health::is_cable(&device_name(d));
        let all: Vec<_> = cpal::default_host().output_devices()?.collect();
        if all.iter().any(|d| is_device(d, &id) && cable(d)) {
            if let Some(d) = all.into_iter().find(|d| !cable(d)) {
                return Ok(d);
            }
        }
    }
    output_device(name)
}

/// The cable's recording side as an endpoint ID.
fn cable_mic() -> Option<String> {
    let all: Vec<_> = cpal::default_host().input_devices().ok()?.collect();
    all.iter().find(|d| crate::health::is_cable_mic(&device_name(d)))?.id().ok().map(|i| i.id().to_string())
}

/// A one-off glitch (xrun) is not worth a banner; real failures are.
fn report(err: &Mutex<String>, e: cpal::Error) {
    if e.kind() != cpal::ErrorKind::Xrun {
        *err.lock().unwrap() = e.to_string();
    }
}

fn db(x: f32) -> f32 {
    20.0 * (x + 1e-9).log10()
}

pub struct Engine {
    pub default_mic: Option<crate::system::DefaultMic>, // Some: apps set to "Default" hear the changed voice
    _streams: Vec<cpal::Stream>,
}

pub struct Links {
    pub shared: Arc<Mutex<Shared>>,
    pub level: Arc<AtomicU32>,
    pub stats: Arc<Mutex<Stats>>,
    pub lab: Arc<Mutex<Lab>>,
    pub error: Arc<Mutex<String>>,
    pub ai: Arc<Mutex<Option<crate::ai::Live>>>, // Some: an AI voice replaces the effects
}

/// `as_mic`: when sending to the cable, also make it the Windows default mic for as long as the engine runs.
pub fn start(input: &str, output: &str, monitor: Option<&str>, as_mic: bool, l: &Links) -> Result<Engine, Box<dyn Error>> {
    crate::system::restore_mic(); // left over from a crash
    let as_mic = as_mic && crate::health::is_cable(output);
    let inp = input_device(input, as_mic)?;
    let ic: cpal::StreamConfig = inp.default_input_config()?.into();
    let (in_ch, sr) = (ic.channels as usize, ic.sample_rate);
    let max_queue = sr as usize / 20; // cap latency at 50 ms

    let main_q: Queue = Default::default();
    let mon_q: Option<Queue> = monitor.filter(|&m| m != output).map(|_| Default::default());
    let mut streams = vec![open_output(output_device(output)?, main_q.clone(), sr, &l.error)?];
    if let (Some(m), Some(q)) = (monitor, &mon_q) {
        streams.push(open_output(listen_device(m)?, q.clone(), sr, &l.error)?);
    }
    l.lab.lock().unwrap().sr = sr;
    *l.stats.lock().unwrap() = Stats { last: Some(Instant::now()), ..Stats::default() };

    let mut fx = Effects::new(sr as f32);
    let mut chain = MicChain::new(sr as f32);
    let (shared, level, stats, lab, err, ai) = (l.shared.clone(), l.level.clone(), l.stats.clone(), l.lab.clone(), l.error.clone(), l.ai.clone());
    let push = move |q: &mut VecDeque<f32>, y: f32| {
        q.push_back(y);
        if q.len() > max_queue {
            q.pop_front();
        }
    };
    let istream = inp.build_input_stream(
        ic,
        move |data: &[f32], _: &_| {
            let s = *shared.lock().unwrap();
            let mut lab = lab.lock().unwrap();
            // One lock per callback, not per sample: the output thread waits on the same queues.
            let (mut mq, mut nq) = (main_q.lock().unwrap(), mon_q.as_ref().map(|q| q.lock().unwrap()));
            let ai = ai.lock().unwrap();
            let mut ai_out = ai.as_ref().map(|a| a.out.lock().unwrap());
            let mut ai_in = Vec::with_capacity(if ai_out.is_some() { data.len() / in_ch } else { 0 });
            let (mut peak, mut raw_sum, mut sum, mut clipped) = (0f32, 0f32, 0f32, 0u32);
            for frame in data.chunks(in_ch) {
                let raw = frame.iter().sum::<f32>() / in_ch as f32;
                if frame.iter().any(|x| x.abs() >= 0.98) || (raw * s.mic.gain).abs() >= 0.98 {
                    clipped += 1;
                }
                raw_sum += raw * raw;
                let x = chain.process(raw, &s.mic);
                sum += x * x;
                if lab.recording {
                    lab.clip.push(x);
                    lab.recording = lab.clip.len() < MAX_CLIP_SECS * sr as usize;
                }
                let y = match ai_out.as_mut() {
                    _ if s.bypass => x,
                    Some(q) => {
                        ai_in.push(x);
                        q.pop_front().unwrap_or(0.0)
                    }
                    None => fx.process(x, &s.p),
                };
                let y = limit(y * s.volume);
                peak = peak.max(y.abs());
                push(&mut mq, y);
                if let Some(q) = nq.as_mut() {
                    push(q, limit(y * s.monitor));
                }
            }
            drop((lab, mq, nq, ai_out));
            if let Some(a) = ai.as_ref() {
                let _ = a.tx.send((sr, (!a.auto || !s.ai_auto).then_some(s.ai_key), ai_in));
            }
            drop(ai);
            level.store(peak.to_bits(), Ordering::Relaxed);

            let n = (data.len() / in_ch).max(1) as f32;
            let (raw_db, lvl) = (db((raw_sum / n).sqrt()), db((sum / n).sqrt()));
            let mut st = stats.lock().unwrap();
            st.last = Some(Instant::now());
            st.level_db = lvl;
            st.recent_db = lvl.max(st.recent_db - 0.05 * n / 480.0); // falls ~5 dB/s
            st.floor_db = if lvl < st.floor_db { lvl } else { st.floor_db + 0.002 * n / 480.0 }; // creeps up slowly
            st.clips = st.clips * 0.98 + clipped as f32;
            st.min_raw_db = st.min_raw_db.min(raw_db);
            st.max_raw_db = st.max_raw_db.max(raw_db);
            if chain.talking {
                st.speech = (st.speech.0 + raw_sum as f64, st.speech.1 + n as f64);
            }
            let (talk, secs) = (raw_db + db(s.mic.gain), n / sr as f32);
            st.talk_db = talk.max(st.talk_db - 0.3 * secs); // falls 0.3 dB/s: pauses don't count as "quiet"
            st.raw_floor_db = if talk < st.raw_floor_db { talk } else { st.raw_floor_db + 0.2 * secs };
        },
        move |e| report(&err, e),
        None,
    )?;
    istream.play()?;
    streams.push(istream);
    let default_mic = cable_mic().filter(|_| as_mic).and_then(|id| crate::system::DefaultMic::take(&id).ok());
    Ok(Engine { default_mic, _streams: streams })
}

fn open_output(out: cpal::Device, q: Queue, in_rate: u32, error: &Arc<Mutex<String>>) -> Result<cpal::Stream, Box<dyn Error>> {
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
        move |e| report(&err, e),
        None,
    )?;
    stream.play()?;
    Ok(stream)
}

/// Plays a finished clip once on the named output. Keep the stream alive while it plays.
pub fn play(device: &str, samples: Vec<f32>, sr: u32) -> Result<cpal::Stream, Box<dyn Error>> {
    open_output(listen_device(device)?, Arc::new(Mutex::new(samples.into())), sr, &Arc::new(Mutex::new(String::new())))
}

/// 16-bit mono PCM WAV file bytes.
pub fn wav(samples: &[f32], sr: u32) -> Vec<u8> {
    let data_len = samples.len() as u32 * 2;
    let mut b = Vec::with_capacity(44 + data_len as usize);
    for (tag, val) in [("RIFF", 36 + data_len), ("WAVE", 0), ("fmt ", 16)] {
        b.extend(tag.as_bytes());
        if tag != "WAVE" {
            b.extend(val.to_le_bytes());
        }
    }
    b.extend(1u16.to_le_bytes()); // PCM
    b.extend(1u16.to_le_bytes()); // mono
    b.extend(sr.to_le_bytes());
    b.extend((sr * 2).to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(data_len.to_le_bytes());
    for s in samples {
        b.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    b
}

/// Runs a clip through a voice offline, with the pitch shifter's start-up delay trimmed off.
pub fn render(clip: &[f32], sr: u32, p: &Params) -> Vec<f32> {
    let mut fx = Effects::new(sr as f32);
    let delay = fx.latency();
    clip.iter().chain(std::iter::repeat_n(&0.0, delay)).map(|&x| limit(fx.process(x, p))).skip(delay).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_header_is_valid() {
        let w = wav(&[0.0, 0.5, -0.5, 1.5], 48000);
        assert_eq!(w.len(), 44 + 8);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()), 36 + 8);
        assert_eq!(&w[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()), 48000);
        assert_eq!(&w[36..40], b"data");
        assert_eq!(i16::from_le_bytes(w[46..48].try_into().unwrap()), 16383);
        assert_eq!(i16::from_le_bytes(w[50..52].try_into().unwrap()), 32767); // clamped
    }

    #[test]
    fn render_keeps_length_and_timing() {
        let mut clip = vec![0.0; 4800];
        clip[1000] = 0.5;
        let out = render(&clip, 48000, &Params::default());
        assert_eq!(out.len(), clip.len());
        let peak = out.iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap().0;
        assert!((peak as i32 - 1000).abs() < 50, "click moved to {peak}");
    }

    /// Real Windows audio: plays a 220 Hz tone into VB-Cable and records it back through the engine.
    #[test]
    #[ignore] // needs VB-Cable; CI installs it on Windows and runs this with --ignored
    fn cable_loopback_records_what_was_played() {
        let find = |list: Vec<String>, n: &str| list.into_iter().find(|d| d.contains(n)).unwrap_or_else(|| panic!("no {n} device"));
        println!("outputs {:?}\ninputs {:?}", outputs(), inputs());
        let cable_in = outputs().into_iter().find(|n| crate::health::is_cable(n) && !n.to_lowercase().contains("16 ch")).expect("no cable output");
        let cable_out = find(inputs(), "CABLE Output");
        // noise cancel off: it rightly removes a steady tone, and this tests the cable path
        let shared = Shared { p: Params::default(), preset: 0, mic: Mic { denoise: 0.0, ..Mic::default() }, volume: 0.0, bypass: true, monitor: 0.0, favs: [None; 9], ai_key: 0.0, ai_auto: false };
        let links = Links { shared: Arc::new(Mutex::new(shared)), level: Default::default(), stats: Default::default(), lab: Default::default(), error: Default::default(), ai: Default::default() };
        // volume 0: the engine's own output also goes to CABLE Input and must not feed back
        let _engine = start(&cable_out, &cable_in, None, true, &links).unwrap();
        assert!(_engine.default_mic.is_some(), "couldn't make the cable the default mic");
        assert_eq!(crate::system::default_device(true, 2), cable_mic());
        let sr = links.lab.lock().unwrap().sr;
        let tone = (0..sr * 2).map(|i| 0.3 * (std::f32::consts::TAU * 220.0 * i as f32 / sr as f32).sin()).collect();
        let _play = play(&cable_in, tone, sr).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        links.lab.lock().unwrap().recording = true;
        std::thread::sleep(std::time::Duration::from_secs(1));
        let clip = std::mem::take(&mut links.lab.lock().unwrap().clip);
        assert_eq!(*links.error.lock().unwrap(), "");
        let rms = (clip.iter().map(|x| x * x).sum::<f32>() / clip.len() as f32).sqrt();
        let ups = clip.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32;
        let hz = ups * sr as f32 / clip.len() as f32;
        println!("sr {sr}, recorded {} samples, rms {rms:.3}, {hz:.0} Hz", clip.len());
        assert!(clip.len() > sr as usize / 2 && rms > 0.05, "cable delivered no sound");
        assert!((hz - 220.0).abs() < 15.0, "tone came back at {hz} Hz");
    }

    /// Default-device switching on real Windows. VB-Cable has two playback ends, so swap those: the runner has only one mic.
    #[test]
    #[ignore]
    fn windows_default_device_can_be_switched() {
        let ids: Vec<String> = cpal::default_host().output_devices().unwrap().map(|d| d.id().unwrap().id().to_string()).collect();
        println!("{ids:?}");
        let old = crate::system::default_device(false, 0).expect("no default output");
        for id in ids.iter().chain([&old]) {
            crate::system::set_default_device(id, 0).unwrap();
            assert_eq!(crate::system::default_device(false, 0).as_ref(), Some(id));
        }
    }
}
