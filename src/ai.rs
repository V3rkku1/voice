// AI voices: RVC voice models (.onnx, as exported by RVC WebUI) run live with ONNX Runtime,
// on the GPU through DirectML when Windows has one, else on the CPU.
// Mic audio goes to a worker thread in 240 ms blocks; converted audio comes back ~0.3-0.5 s later.
// Skipped: RMVPE pitch model (the YIN tracker from dsp is used), feature index retrieval, speaker picker (speaker 0).
use crate::dsp::{Biquad, LOWPASS, yin};
use ort::session::Session;
use ort::value::Tensor;
use std::collections::VecDeque;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Speech encoders RVC models need, downloaded once. v2 models take 768 features, v1 models 256.
pub const ENCODERS: [&str; 2] = ["vec-768-layer-12.onnx", "vec-256-layer-9.onnx"];
pub const ENCODER_URL: &str = "https://huggingface.co/NaruseMioShirakana/MoeSS-SUBModel/resolve/main/";
/// Voices offered as a one-click download. Not bundled: 55-115 MB each. Picked by DNSMOS score and Whisper
/// word errors on converted speech; the old Woman 1 and 2 scored worst and are gone.
/// Woman 6, Man 5: Wismut/RVC_US_* (Apache 2.0). Woman 7-9, Man 3-4, 6: Nekochu/RVC-VCTK_Voice-sample
/// (Apache 2.0, trained on the VCTK corpus, CC BY 4.0). Woman 3: ozada/onnx_rvc (MIT).
/// Man 1-2, Woman 4-5: ampixa/nepali-rvc-voices-v1 (CC BY 4.0, trained on ai4bharat/indicvoices_r, CC BY 4.0).
pub const STARTER: [(&str, &str); 13] = [
    ("Woman 6", "https://huggingface.co/Wismut/RVC_US_Female_1/resolve/main/Female_1.pth"),
    ("Woman 7", "https://huggingface.co/Nekochu/RVC-VCTK_Voice-sample/resolve/main/F/p323/rmvpe/Fp323rmvpe.pth"),
    ("Woman 8", "https://huggingface.co/Nekochu/RVC-VCTK_Voice-sample/resolve/main/F/p238/rmvpe/Fp238rmvpe.pth"),
    ("Woman 9", "https://huggingface.co/Nekochu/RVC-VCTK_Voice-sample/resolve/main/F/p231/rmvpe/Fp231rmvpe.pth"),
    ("Woman 3", "https://huggingface.co/ozada/onnx_rvc/resolve/main/woman_3.onnx"),
    ("Woman 4", "https://huggingface.co/ampixa/nepali-rvc-voices-v1/resolve/main/browser-dynamic-v1/models/ne_rvc_f01.dynamic.mixed.onnx"),
    ("Woman 5", "https://huggingface.co/ampixa/nepali-rvc-voices-v1/resolve/main/browser-dynamic-v1/models/ne_rvc_f02.dynamic.mixed.onnx"),
    ("Man 3", "https://huggingface.co/Nekochu/RVC-VCTK_Voice-sample/resolve/main/M/p311/Mp311.pth"),
    ("Man 4", "https://huggingface.co/Nekochu/RVC-VCTK_Voice-sample/resolve/main/M/p274/Mp274.pth"),
    ("Man 5", "https://huggingface.co/Wismut/RVC_US_Male_1/resolve/main/Male_1.pth"),
    ("Man 6", "https://huggingface.co/Nekochu/RVC-VCTK_Voice-sample/resolve/main/M/p226/rmvpe/Mp226rmvpe.pth"),
    ("Man 1", "https://huggingface.co/ampixa/nepali-rvc-voices-v1/resolve/main/browser-dynamic-v1/models/ne_rvc_m01.dynamic.mixed.onnx"),
    ("Man 2", "https://huggingface.co/ampixa/nepali-rvc-voices-v1/resolve/main/browser-dynamic-v1/models/ne_rvc_m02.dynamic.mixed.onnx"),
];

const SR: usize = 16000; // model input rate
const HOP: usize = 160; // one RVC frame = 10 ms
const BLOCK: usize = 3840; // new audio per run: 240 ms, a multiple of the encoder's 320-sample step
const WINDOW: usize = 3 * BLOCK; // with older audio before it, so words keep their sound
const FADE: f32 = 0.04; // seconds of crossfade between blocks
const SEARCH: f32 = 0.01; // seconds searched for the join where both blocks line up
const QUIET: f32 = 0.001; // -60 dBFS peak: nothing to convert
const MAX_OUT: f32 = 0.6; // seconds queued before old audio is dropped

/// ONNX Runtime allows one environment per process: every voice shares it.
pub static ENV: std::sync::LazyLock<Result<ort::environment::Environment, String>> = std::sync::LazyLock::new(|| ort::init().build().map_err(|e| e.to_string()));

pub type Msg = (u32, Option<f32>, Vec<f32>); // device rate, pitch shift in semitones (None: match the voice), mono mic samples

/// Typical pitch in Hz of a voice, going by its name. None when the name doesn't say.
pub fn natural_pitch(voice: &str) -> Option<f32> {
    let name = voice.to_lowercase();
    let is = |words: &[&str]| name.split(|c: char| !c.is_alphabetic()).any(|w| words.contains(&w));
    if is(&["woman", "women", "female", "girl", "lady"]) { Some(205.0) } else if is(&["man", "men", "male", "guy", "boy"]) { Some(115.0) } else { None }
}

/// A running AI voice. The audio thread sends mic samples and pops converted ones.
pub struct Live {
    pub tx: Sender<Msg>,
    pub out: Arc<Mutex<VecDeque<f32>>>,
    pub status: Arc<Mutex<String>>,
    pub auto: bool, // the voice's natural pitch is known
}

/// Where AI voice files live: %APPDATA%\Voice Changer\models.
pub fn dir() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default().join("Voice Changer").join("models")
}

/// Voice model names (file names without .onnx) in `dir`. Encoder files are not voices.
pub fn list(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("onnx")))
        .filter_map(|p| p.file_stem()?.to_str().map(String::from))
        .filter(|n| !n.starts_with("vec-"))
        .collect();
    v.sort();
    v
}

pub fn start(dir: &Path, voice: &str) -> Live {
    let (tx, rx) = channel();
    let auto = natural_pitch(voice).is_some();
    let (out, status) = (Arc::new(Mutex::new(VecDeque::new())), Arc::new(Mutex::new("Loading AI voice…".to_string())));
    let (o, st, dir, voice) = (out.clone(), status.clone(), dir.to_path_buf(), voice.to_string());
    std::thread::spawn(move || {
        if let Err(e) = worker(&dir, &voice, rx, &o, &st) {
            *st.lock().unwrap() = format!("AI voice failed: {e}");
        }
    });
    Live { tx, out, status, auto }
}

/// GPU (DirectML) session when it works, else CPU. Also says which one runs, and why not the GPU.
fn session(env: &ort::environment::Environment, path: &Path) -> Result<(Session, String), Box<dyn Error>> {
    #[allow(unused_mut)]
    let mut device = "CPU".to_string();
    // DirectML.dll is delay-loaded (.cargo/config.toml): only touch the GPU path when the installer put it next to the exe.
    #[cfg(windows)]
    if std::env::current_exe().is_ok_and(|e| e.with_file_name("DirectML.dll").exists()) {
        let gpu = || -> Result<Session, Box<dyn Error>> {
            Ok(Session::builder(env)?
                .with_memory_pattern(false)? // DirectML needs these two off
                .with_parallel_execution(false)?
                .with_execution_providers([ort::ep::DirectML::default().build().error_on_failure()])?
                .commit_from_file(path)?)
        };
        match gpu() {
            Ok(s) => return Ok((s, "GPU".into())),
            Err(e) => device = format!("CPU (GPU failed: {e})"),
        }
    }
    Ok((Session::builder(env)?.commit_from_file(path)?, device))
}

struct Models {
    enc: Session,
    voice_model: Session,
    names: [&'static str; 3], // pitch-in-Hz, speaker and noise inputs: RVC WebUI and Applio exports name them differently
    rng: u32,
    diff: Vec<f32>,
    goal: Option<f32>, // the voice's natural pitch
    heard: Vec<f32>,   // your pitch so far, for matching it to the goal
}

const ENOUGH: usize = 1000; // pitch frames (10 ms) that settle the match, so it stops moving

impl Models {
    /// Converts 16 kHz audio. Returns the new voice and its sample rate.
    fn convert(&mut self, w: &[f32], key: Option<f32>) -> Result<(Vec<f32>, usize), Box<dyn Error>> {
        let name = self.enc.inputs()[0].name().to_string();
        let out = self.enc.run(ort::inputs![name => Tensor::from_array(([1usize, 1, w.len()], w.to_vec()))?])?;
        let (shape, feats) = out[0].try_extract_tensor::<f32>()?;
        let (t, c) = (shape[1] as usize, shape[2] as usize);
        // The encoder gives 50 frames/s, RVC wants 100: repeat each frame.
        let n = 2 * t;
        let phone: Vec<f32> = feats.chunks(c).flat_map(|f| f.iter().chain(f)).copied().collect();
        drop(out);

        let maxl = SR / 70; // lowest pitch tracked: 70 Hz
        let mut pitchf: Vec<f32> = (0..n)
            .map(|i| {
                let c = (i * HOP + HOP / 2).clamp(maxl, w.len() - maxl); // edge frames reuse the nearest full window
                yin(&w[c - maxl..c + maxl], SR / 500, &mut self.diff).map_or(0.0, |p| SR as f32 / p)
            })
            .collect();
        if self.heard.len() < ENOUGH {
            self.heard.extend(pitchf.iter().filter(|&&f| f > 0.0));
            self.heard.sort_by(f32::total_cmp);
        }
        let auto = || Some((12.0 * (self.goal? / self.heard.get(self.heard.len() / 2)?).log2()).round());
        let shift = 2f32.powf(key.or_else(auto).unwrap_or(0.0) / 12.0);
        pitchf.iter_mut().for_each(|f| *f *= shift);
        // RVC's coarse pitch: mel scale 50-1100 Hz mapped to 1..255, 1 = unvoiced.
        let mel = |f: f32| 1127.0 * (1.0 + f / 700.0).ln();
        let (lo, hi) = (mel(50.0), mel(1100.0));
        let pitch: Vec<i64> = pitchf.iter().map(|&f| if f > 0.0 { ((mel(f) - lo) * 254.0 / (hi - lo) + 1.0).round().clamp(1.0, 255.0) as i64 } else { 1 }).collect();
        let rnd: Vec<f32> = (0..192 * n).map(|_| self.gauss()).collect();

        let out = self.voice_model.run(ort::inputs![
            "phone" => Tensor::from_array(([1usize, n, c], phone))?,
            "phone_lengths" => Tensor::from_array(([1usize], vec![n as i64]))?,
            "pitch" => Tensor::from_array(([1usize, n], pitch))?,
            self.names[0] => Tensor::from_array(([1usize, n], pitchf))?,
            self.names[1] => Tensor::from_array(([1usize], vec![0i64]))?,
            self.names[2] => Tensor::from_array(([1usize, 192, n], rnd))?,
        ])?;
        let audio = out[0].try_extract_tensor::<f32>()?.1.to_vec();
        let sr = (audio.len() * 100 / n.max(1) + 50) / 100 * 100; // whole hundreds: 32000, 40000, 48000
        Ok((audio, sr))
    }

    /// Standard normal noise (Box-Muller over xorshift).
    fn gauss(&mut self) -> f32 {
        let mut u = || {
            self.rng ^= self.rng << 13;
            self.rng ^= self.rng >> 17;
            self.rng ^= self.rng << 5;
            ((self.rng >> 8) as f32 + 1.0) / (1u32 << 24) as f32
        };
        let (a, b) = (u(), u());
        (-2.0f32 * a.ln()).sqrt() * (std::f32::consts::TAU * b).cos()
    }
}

/// Offset into `new` (0..=search) where it best lines up with `tail`, so the crossfade doesn't cancel the voice.
fn best_join(tail: &[f32], new: &[f32], search: usize) -> usize {
    let score = |o: usize| {
        let (dot, energy) = tail.iter().zip(&new[o..]).fold((0.0, 1e-9f32), |(d, e), (t, x)| (d + t * x, e + x * x));
        dot / energy.sqrt()
    };
    (0..=search).rev().max_by(|&a, &b| score(a).total_cmp(&score(b))).unwrap_or(0)
}

/// Silero voice detector (MIT, assets/silero-vad.onnx): true while someone talks, false for keys, clicks and fans.
pub struct Vad {
    model: Session,
    down: Resample,
    buf: Vec<f32>, // 64 old samples the model wants for context, then up to 512 new ones
    state: Vec<f32>,
    hold: u32, // blocks of 32 ms left before it counts as silence
}

impl Vad {
    pub fn new() -> Result<Self, Box<dyn Error>> {
        let env = ENV.as_ref().map_err(|e| e.clone())?;
        let model = Session::builder(env)?.with_intra_threads(1)?.commit_from_memory(include_bytes!("../assets/silero-vad.onnx"))?;
        Ok(Self { model, down: Resample::new(), buf: vec![0.0; 64], state: vec![0.0; 256], hold: 0 })
    }

    pub fn run(&mut self, x: f32, sr: f32) -> bool {
        self.down.run(&[x], sr as usize, SR, &mut self.buf);
        if self.buf.len() >= 64 + 512 {
            let p = self.talk().unwrap_or(1.0); // if it ever fails, let the voice through
            self.buf.drain(..512);
            // Opens on likely speech; stays open 0.3 s past the last hint of it so word endings survive.
            self.hold = if p > 0.2 || (p > 0.1 && self.hold > 0) { 9 } else { self.hold.saturating_sub(1) };
        }
        self.hold > 0
    }

    fn talk(&mut self) -> Result<f32, Box<dyn Error>> {
        let out = self.model.run(ort::inputs![
            "input" => Tensor::from_array(([1usize, 64 + 512], self.buf[..64 + 512].to_vec()))?,
            "state" => Tensor::from_array(([2usize, 1, 128], std::mem::take(&mut self.state)))?,
            "sr" => Tensor::from_array(([0usize; 0], vec![SR as i64]))?,
        ])?;
        self.state = out[1].try_extract_tensor::<f32>()?.1.to_vec();
        Ok(out[0].try_extract_tensor::<f32>()?.1[0])
    }
}

/// Linear resampler with an optional anti-alias low-pass in front.
struct Resample {
    pos: f64,
    prev: f32,
    lp: [Biquad; 2],
}

impl Resample {
    fn new() -> Self {
        Self { pos: 0.0, prev: 0.0, lp: Default::default() }
    }

    fn run(&mut self, input: &[f32], from: usize, to: usize, out: &mut impl Extend<f32>) {
        let step = from as f64 / to as f64;
        for &x in input {
            let x = if to < from { self.lp.iter_mut().fold(x, |y, f| f.run(y, LOWPASS, to as f32 * 0.45, 0.0, from as f32)) } else { x };
            // emit every output sample that falls between prev and x
            while self.pos < 1.0 {
                out.extend([self.prev + (x - self.prev) * self.pos as f32]);
                self.pos += step;
            }
            self.pos -= 1.0;
            self.prev = x;
        }
    }
}

fn worker(dir: &Path, voice: &str, rx: Receiver<Msg>, out: &Mutex<VecDeque<f32>>, status: &Mutex<String>) -> Result<(), Box<dyn Error>> {
    let env = ENV.as_ref().map_err(|e| e.clone())?;
    let (voice_model, device) = session(env, &dir.join(format!("{voice}.onnx")))?;
    let dim = voice_model.inputs().iter().find(|i| i.name() == "phone").and_then(|i| i.dtype().tensor_shape()?.last().copied());
    let enc_file = ENCODERS[(dim == Some(256)) as usize];
    let enc_path = dir.join(enc_file);
    if !enc_path.exists() {
        return Err(format!("{enc_file} is missing: download it from {ENCODER_URL}{enc_file} into the models folder.").into());
    }
    let (enc, _) = session(env, &enc_path)?;
    let applio = voice_model.inputs().iter().any(|i| i.name() == "nsff0");
    let names = if applio { ["nsff0", "sid", "noise"] } else { ["pitchf", "ds", "rnd"] };
    let mut m = Models { enc, voice_model, names, rng: 0x9E37_79B9, diff: vec![0.0; SR / 70 + 1], goal: natural_pitch(voice), heard: vec![] };
    let (mut window, mut pending, mut tail) = (vec![0.0f32; WINDOW], Vec::new(), Vec::<f32>::new());
    // The first run is slow (the GPU compiles the model): do it before you talk. Also tells the voice's sample rate.
    let mut osr = m.convert(&window, None)?.1;
    *status.lock().unwrap() = format!("AI voice running on {device}");

    let (mut down, mut up) = (Resample::new(), Resample::new());
    let mut seg = Vec::new();
    let mut slowest = 0.0f32; // seconds a block takes to convert, slowly forgetting old peaks
    for (sr, key, samples) in rx {
        let sr = sr as usize;
        down.run(&samples, sr, SR, &mut pending);
        if pending.len() > 3 * BLOCK {
            // Falling behind: skip old audio instead of letting the delay grow.
            pending.drain(..pending.len() - BLOCK);
            *status.lock().unwrap() = format!("AI voice is too slow on {device}: try a smaller model");
        }
        while pending.len() >= BLOCK {
            window.drain(..BLOCK);
            window.extend(pending.drain(..BLOCK));
            let t0 = Instant::now();
            // Silence in, silence out: models breathe and mumble on it, and it wastes the graphics card.
            let quiet = window.iter().all(|x| x.abs() < QUIET);
            let audio = if quiet {
                vec![0.0; WINDOW * osr / SR]
            } else {
                let (audio, rate) = m.convert(&window, key)?;
                osr = rate;
                audio
            };
            let (b, f, search) = (BLOCK * osr / SR, (FADE * osr as f32) as usize, (SEARCH * osr as f32) as usize);
            if audio.len() < b + f + search {
                return Err("model gave too little audio".into());
            }
            // Play the newest block minus a fade's worth (the very end is least accurate),
            // blended into the end of the last block.
            let first = audio.len() - f - search - b;
            let from = first + best_join(&tail, &audio[first..], search);
            let end = from + b;
            seg.clear();
            seg.extend_from_slice(&audio[from..end]);
            for (i, t) in tail.iter().enumerate().take(f) {
                let k = i as f32 / f as f32;
                seg[i] = t * (1.0 - k) + seg[i] * k;
            }
            tail.clear();
            tail.extend_from_slice(&audio[end..end + f]);
            let mut q = out.lock().unwrap();
            let waiting = q.len();
            up.run(&seg, osr, sr, &mut *q);
            if quiet {
                // A hiccup leaves extra delay behind for good. Win it back in pauses, keeping enough queued for the next block.
                let spare = waiting.saturating_sub(((slowest + 0.05) * sr as f32) as usize);
                let silent = (q.len() - waiting).saturating_sub((FADE * sr as f32) as usize + 1);
                let keep = q.len() - spare.min(silent);
                q.truncate(keep);
            }
            let max = (MAX_OUT * sr as f32) as usize;
            if q.len() > max {
                let extra = q.len() - max;
                q.drain(..extra);
            }
            drop(q);
            slowest = t0.elapsed().as_secs_f32().max(slowest * 0.98);
            if t0.elapsed().as_secs_f32() < BLOCK as f32 / SR as f32 {
                *status.lock().unwrap() = format!("AI voice running on {device}");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the whole path with tiny stand-in models (tests/fixtures/make.py):
    /// the fake voice outputs each frame's pitch, so the output level is the tracked pitch in Hz.
    #[test]
    fn pipeline_tracks_pitch_and_keeps_time() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        assert_eq!(list(&dir), ["test-voice"]);
        let live = start(&dir, "test-voice");
        let sr = 48000;
        let tone: Vec<f32> = (0..sr * 2).map(|i| 0.3 * (std::f32::consts::TAU * 220.0 * i as f32 / sr as f32).sin()).collect();
        for c in tone.chunks(480) {
            live.tx.send((sr as u32, Some(12.0), c.to_vec())).unwrap();
        }
        drop(live.tx);
        for _ in 0..200 {
            if live.status.lock().unwrap().contains("running") && live.out.lock().unwrap().len() >= sr {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
        let st = live.status.lock().unwrap().clone();
        println!("{st}");
        assert!(st.contains("running"), "{st}");
        let out: Vec<f32> = live.out.lock().unwrap().iter().copied().collect();
        // 2 s in = 8 blocks; the queue caps at MAX_OUT, so check the newest audio
        assert!(out.len() >= (MAX_OUT * sr as f32) as usize - 10, "only {} samples out", out.len());
        let last = &out[out.len() - sr / 10..];
        let avg = last.iter().sum::<f32>() / last.len() as f32;
        assert!((avg - 440.0).abs() < 10.0, "pitch {avg} Hz, want 440 (220 Hz + 12 semitones)");
    }

    /// Picking a second voice used to fail with "only one environment is allowed per process".
    #[test]
    fn switching_voices_works() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        for _ in 0..2 {
            let live = start(&dir, "test-voice");
            let st = (0..100)
                .map(|_| {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    live.status.lock().unwrap().clone()
                })
                .find(|s| !s.contains("Loading"))
                .unwrap_or_default();
            assert!(st.contains("running"), "{st}");
        }
    }

    /// Real models: AI_MODELS=<folder with vec-768-layer-12.onnx> AI_VOICE=<name> cargo test --release -- --ignored real_model
    #[test]
    #[ignore]
    fn real_model_keeps_up() {
        let (Some(dir), Some(voice)) = (std::env::var_os("AI_MODELS"), std::env::var("AI_VOICE").ok()) else { return };
        let live = start(Path::new(&dir), &voice);
        let sr = 48000;
        // 150 Hz buzz with a vowel-ish lilt, 3 s, sent in real time
        let src: Vec<f32> = (0..sr * std::env::var("AI_SECS").map_or(3, |s| s.parse().unwrap())).map(|i| { let t = i as f32 / sr as f32; 0.2 * ((std::f32::consts::TAU * 150.0 * t).sin() + 0.5 * (std::f32::consts::TAU * 450.0 * t).sin()) }).collect();
        while !live.status.lock().unwrap().contains("running") {
            assert!(!live.status.lock().unwrap().contains("failed"), "{}", live.status.lock().unwrap());
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let mut played = 0usize;
        for c in src.chunks(480) {
            live.tx.send((sr as u32, Some(0.0), c.to_vec())).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(10));
            played += live.out.lock().unwrap().drain(..).map(|x| x.abs()).filter(|&x| x > 0.01).count();
        }
        let st = live.status.lock().unwrap().clone();
        println!("{st}; {played} loud samples out");
        assert!(st.contains("running") && played > sr, "{st}, {played}");
    }

    #[test]
    fn natural_pitch_reads_whole_words() {
        assert_eq!(natural_pitch("Woman 3"), Some(205.0));
        assert_eq!(natural_pitch("Male_1"), Some(115.0));
        assert_eq!(natural_pitch("Megaman"), None);
    }

    /// Keys and clicks must not count as talking. Real speech is covered by hand (no recording in the repo).
    #[test]
    fn clicks_are_not_talking() {
        let mut v = Vad::new().unwrap();
        let mut seed = 1u32;
        let opened = (0..96000).filter(|i| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let r = seed as f32 / u32::MAX as f32 - 0.5;
            v.run(if i % 9000 < 300 { r * 0.8 } else { r * 0.002 }, 48000.0)
        }).count();
        assert_eq!(opened, 0);
    }

    #[test]
    fn join_lines_up_waves() {
        let wave = |from: usize, n: usize| (from..from + n).map(|i| (i as f32 * std::f32::consts::TAU / 200.0).sin()).collect::<Vec<_>>();
        // new block starts half a wave early: a plain crossfade would cancel to silence
        assert_eq!(best_join(&wave(100, 1600), &wave(0, 2000), 400), 100);
        assert_eq!(best_join(&[], &wave(0, 2000), 400), 0); // first block: nothing to match
    }

    #[test]
    fn silence_stays_silent() {
        let live = start(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"), "test-voice");
        live.tx.send((48000, None, vec![0.0; 24000])).unwrap(); // the fake voice would answer with a non-zero level
        for _ in 0..200 {
            if live.out.lock().unwrap().len() > 11520 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let out = live.out.lock().unwrap();
        // second block shortened: nobody is listening, so its delay is won back
        assert!((11521..20000).contains(&out.len()) && out.iter().all(|&x| x == 0.0), "{} samples, {}", out.len(), live.status.lock().unwrap());
    }

    #[test]
    fn resample_keeps_duration() {
        let mut r = Resample::new();
        let mut out = Vec::new();
        for c in vec![0.0; 48000].chunks(480) {
            r.run(c, 48000, 16000, &mut out);
        }
        assert!((out.len() as i32 - 16000).abs() <= 1, "{}", out.len());
    }
}
