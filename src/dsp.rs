use std::f32::consts::PI;
use std::f64::consts::PI as PI64;

#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)] // settings saved by older versions still load
pub struct Params {
    pub pitch: f32,
    pub formant: f32,
    pub wobble: f32,
    pub robot: f32,
    pub robot_hz: f32,
    pub echo: f32,
    pub chorus: f32,
    pub reverb: f32,
    pub room: f32,
    pub drive: f32,
    pub tone_hz: f32,
    pub tone_db: f32,
    pub lowcut: f32,
    pub highcut: f32,
    pub hold: f32,
    pub bits: f32,
    pub noise: f32,
    pub dropout: f32,
}

const N: Params = Params {
    pitch: 1.0, formant: 1.0, wobble: 0.0, robot: 0.0, robot_hz: 50.0, echo: 0.0, chorus: 0.0, reverb: 0.0, room: 0.5, drive: 0.0,
    tone_hz: 1000.0, tone_db: 0.0, lowcut: 20.0, highcut: 20000.0,
    hold: 1.0, bits: 0.0, noise: 0.0, dropout: 0.0,
};

pub const GROUPS: [&str; 6] = ["Realistic", "Characters", "Creatures", "Fun", "Places", "Bad mic"];

/// (group, "emoji name", params). Character presets are generic style-alikes, not copies of real voices.
pub const PRESETS: &[(&str, &str, Params)] = &[
    ("Realistic", "👩 Woman", Params { pitch: 1.65, formant: 1.18, ..N }),
    ("Realistic", "👨 Man", Params { pitch: 0.62, formant: 0.86, ..N }),
    ("Realistic", "👧 Girl", Params { pitch: 1.9, formant: 1.3, ..N }),
    ("Realistic", "👦 Boy", Params { pitch: 1.45, formant: 1.2, ..N }),
    ("Realistic", "💁 Teen girl", Params { pitch: 1.75, formant: 1.22, ..N }),
    ("Realistic", "🧑 Teen boy", Params { pitch: 1.2, formant: 1.08, ..N }),
    ("Realistic", "👵 Old woman", Params { pitch: 1.5, formant: 1.12, wobble: 0.025, highcut: 7000.0, ..N }),
    ("Realistic", "👴 Old man", Params { pitch: 0.85, formant: 0.93, wobble: 0.03, highcut: 6000.0, ..N }),
    ("Realistic", "🎙 Deep host", Params { pitch: 0.85, formant: 0.95, tone_hz: 120.0, tone_db: 4.0, drive: 8.0, ..N }),
    ("Realistic", "🌸 Soft woman", Params { pitch: 1.55, formant: 1.15, tone_hz: 3000.0, tone_db: -3.0, highcut: 9000.0, ..N }),
    ("Realistic", "🎵 Baritone", Params { pitch: 0.7, formant: 0.9, tone_hz: 150.0, tone_db: 2.0, ..N }),
    ("Realistic", "💋 Husky woman", Params { pitch: 1.45, formant: 1.1, drive: 12.0, tone_hz: 400.0, tone_db: 3.0, ..N }),
    ("Characters", "🧽 Sponge", Params { pitch: 1.4, formant: 1.25, wobble: 0.01, tone_hz: 1500.0, tone_db: 8.0, lowcut: 200.0, ..N }),
    ("Characters", "🦆 Duck", Params { pitch: 1.15, formant: 1.7, robot: 0.2, robot_hz: 60.0, drive: 20.0, tone_hz: 2000.0, tone_db: 10.0, lowcut: 500.0, ..N }),
    ("Characters", "🐭 Cartoon mouse", Params { pitch: 1.9, formant: 1.7, tone_hz: 3000.0, tone_db: 4.0, ..N }),
    ("Characters", "🌑 Dark lord", Params { pitch: 0.75, formant: 0.8, robot: 0.1, robot_hz: 40.0, drive: 25.0, tone_hz: 800.0, tone_db: 6.0, lowcut: 80.0, reverb: 0.15, room: 0.3, ..N }),
    ("Characters", "🎬 Trailer guy", Params { pitch: 0.78, formant: 0.9, drive: 15.0, reverb: 0.25, room: 0.7, tone_hz: 100.0, tone_db: 6.0, ..N }),
    ("Characters", "📖 Narrator", Params { pitch: 0.92, formant: 0.97, reverb: 0.15, room: 0.3, tone_hz: 150.0, tone_db: 3.0, ..N }),
    ("Characters", "🦸 Superhero", Params { pitch: 0.8, formant: 0.9, drive: 10.0, reverb: 0.2, room: 0.6, tone_hz: 200.0, tone_db: 4.0, ..N }),
    ("Characters", "😈 Villain", Params { pitch: 0.6, formant: 0.7, robot: 0.15, robot_hz: 30.0, reverb: 0.3, room: 0.7, drive: 15.0, lowcut: 60.0, ..N }),
    ("Characters", "🤵 Butler bot", Params { pitch: 1.05, formant: 1.1, robot: 0.35, robot_hz: 90.0, tone_hz: 2500.0, tone_db: 6.0, highcut: 8000.0, ..N }),
    ("Characters", "☠ Pirate", Params { pitch: 0.85, formant: 0.92, drive: 20.0, wobble: 0.01, tone_hz: 300.0, tone_db: 4.0, ..N }),
    ("Characters", "👻 Ghost", Params { pitch: 1.1, formant: 1.05, wobble: 0.04, reverb: 0.6, room: 0.9, highcut: 5000.0, ..N }),
    ("Characters", "✨ Fairy", Params { pitch: 1.6, formant: 1.5, chorus: 0.5, reverb: 0.3, room: 0.6, highcut: 12000.0, ..N }),
    ("Creatures", "👹 Demon", Params { pitch: 0.5, formant: 0.6, robot: 0.2, robot_hz: 20.0, drive: 70.0, reverb: 0.3, room: 0.8, ..N }),
    ("Creatures", "🐉 Dragon", Params { pitch: 0.45, formant: 0.55, robot: 0.1, robot_hz: 25.0, drive: 60.0, reverb: 0.3, room: 0.8, ..N }),
    ("Creatures", "💀 Zombie", Params { pitch: 0.75, formant: 0.8, wobble: 0.06, drive: 30.0, highcut: 3500.0, ..N }),
    ("Creatures", "🏔 Giant", Params { pitch: 0.5, formant: 0.6, reverb: 0.3, room: 0.8, lowcut: 40.0, ..N }),
    ("Creatures", "👊 Orc", Params { pitch: 0.6, formant: 0.68, drive: 45.0, tone_hz: 300.0, tone_db: 5.0, ..N }),
    ("Creatures", "👺 Goblin", Params { pitch: 1.5, formant: 1.35, drive: 35.0, tone_hz: 2500.0, tone_db: 6.0, ..N }),
    ("Creatures", "🗿 Troll", Params { pitch: 0.5, formant: 0.65, drive: 20.0, wobble: 0.02, ..N }),
    ("Creatures", "🐺 Werewolf", Params { pitch: 0.7, formant: 0.75, drive: 55.0, wobble: 0.04, ..N }),
    ("Creatures", "🦇 Vampire", Params { pitch: 0.85, formant: 0.9, reverb: 0.35, room: 0.6, tone_hz: 3000.0, tone_db: 3.0, ..N }),
    ("Creatures", "😼 Gremlin", Params { pitch: 1.5, formant: 1.4, wobble: 0.05, drive: 50.0, ..N }),
    ("Creatures", "👽 Alien", Params { pitch: 1.3, formant: 1.3, robot: 0.6, robot_hz: 130.0, echo: 0.4, ..N }),
    ("Creatures", "🐝 Insect", Params { pitch: 1.7, formant: 1.6, robot: 0.6, robot_hz: 180.0, ..N }),
    ("Fun", "🙂 Normal", N),
    ("Fun", "🐿 Chipmunk", Params { pitch: 1.8, formant: 1.8, ..N }),
    ("Fun", "🎈 Helium", Params { pitch: 2.0, formant: 1.5, ..N }),
    ("Fun", "🐻 Deep", Params { pitch: 0.65, formant: 0.75, ..N }),
    ("Fun", "🐢 Slow-mo", Params { pitch: 0.55, formant: 0.55, ..N }),
    ("Fun", "🤖 Robot", Params { robot: 1.0, echo: 0.2, drive: 10.0, ..N }),
    ("Fun", "⚙ Cyborg", Params { pitch: 0.9, formant: 0.95, robot: 0.5, robot_hz: 70.0, chorus: 0.5, ..N }),
    ("Fun", "🎶 Choir", Params { chorus: 1.0, reverb: 0.4, room: 0.7, ..N }),
    ("Fun", "👾 Monster", Params { pitch: 0.55, formant: 0.6, robot: 0.3, robot_hz: 30.0, echo: 0.1, drive: 40.0, ..N }),
    ("Fun", "🌊 Underwater", Params { wobble: 0.03, echo: 0.3, highcut: 600.0, ..N }),
    ("Fun", "🛰 Space radio", Params { robot: 0.3, robot_hz: 120.0, lowcut: 300.0, highcut: 4000.0, noise: 0.01, reverb: 0.2, ..N }),
    ("Places", "🛁 Bathroom", Params { reverb: 0.5, room: 0.3, highcut: 9000.0, ..N }),
    ("Places", "🏠 Small room", Params { reverb: 0.3, room: 0.2, ..N }),
    ("Places", "🏛 Hall", Params { reverb: 0.5, room: 0.7, ..N }),
    ("Places", "⛪ Church", Params { reverb: 0.6, room: 0.95, ..N }),
    ("Places", "🏟 Stadium", Params { reverb: 0.5, room: 0.9, echo: 0.2, drive: 10.0, lowcut: 200.0, ..N }),
    ("Places", "🏞 Cave", Params { pitch: 0.9, formant: 0.9, echo: 0.5, reverb: 0.4, room: 0.8, highcut: 6000.0, ..N }),
    ("Places", "🏜 Canyon", Params { echo: 0.6, reverb: 0.2, room: 0.5, ..N }),
    ("Places", "🚀 Space station", Params { reverb: 0.4, room: 0.8, chorus: 0.3, robot: 0.1, robot_hz: 50.0, ..N }),
    ("Bad mic", "🎧 Cheap mic", Params { lowcut: 300.0, highcut: 4000.0, bits: 8.0, noise: 0.01, drive: 20.0, ..N }),
    ("Bad mic", "🥔 Potato mic", Params { lowcut: 400.0, highcut: 2500.0, hold: 8.0, bits: 4.0, noise: 0.02, drive: 50.0, ..N }),
    ("Bad mic", "☎ Phone", Params { lowcut: 300.0, highcut: 3400.0, hold: 6.0, bits: 8.0, noise: 0.005, ..N }),
    ("Bad mic", "📟 Walkie-talkie", Params { lowcut: 500.0, highcut: 2800.0, drive: 60.0, noise: 0.03, ..N }),
    ("Bad mic", "📶 Laggy", Params { lowcut: 200.0, highcut: 5000.0, hold: 3.0, bits: 6.0, dropout: 0.5, ..N }),
    ("Bad mic", "📻 Radio", Params { lowcut: 500.0, highcut: 3000.0, drive: 30.0, noise: 0.01, ..N }),
    ("Bad mic", "📢 Megaphone", Params { lowcut: 600.0, highcut: 3500.0, drive: 80.0, echo: 0.1, ..N }),
    ("Bad mic", "🔊 Too loud", Params { drive: 100.0, bits: 6.0, lowcut: 150.0, ..N }),
];

impl Default for Params {
    fn default() -> Self { N }
}

/// RBJ biquad. Coefficients recomputed only when the settings change.
#[derive(Default)]
struct Biquad { key: (u8, f32, f32), b: [f32; 3], a: [f32; 2], x: [f32; 2], y: [f32; 2] }

const LOWPASS: u8 = 1;
const HIGHPASS: u8 = 2;
const BELL: u8 = 3;

impl Biquad {
    fn run(&mut self, x: f32, kind: u8, f: f32, db: f32, sr: f32) -> f32 {
        if self.key != (kind, f, db) {
            self.key = (kind, f, db);
            let w = 2.0 * PI * f.min(sr * 0.45) / sr;
            let (c, s) = (w.cos(), w.sin());
            let (b, a0, a) = if kind == BELL {
                let (alpha, g) = (s / (2.0 * 1.4), 10f32.powf(db / 40.0));
                ([1.0 + alpha * g, -2.0 * c, 1.0 - alpha * g], 1.0 + alpha / g, [-2.0 * c, 1.0 - alpha / g])
            } else {
                let (alpha, sg) = (s / (2.0 * 0.707), if kind == HIGHPASS { -1.0 } else { 1.0 });
                let b0 = (1.0 - sg * c) / 2.0;
                ([b0, sg * 2.0 * b0, b0], 1.0 + alpha, [-2.0 * c, 1.0 - alpha])
            };
            self.b = b.map(|v| v / a0);
            self.a = a.map(|v| v / a0);
        }
        let y = self.b[0] * x + self.b[1] * self.x[0] + self.b[2] * self.x[1] - self.a[0] * self.y[0] - self.a[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

const RING: i64 = 1 << 14;
const MAX_FORMANT: f32 = 1.8;

/// TD-PSOLA: two-period grains cut at pitch-synchronous marks, re-spaced to change pitch and
/// resampled to move formants on their own. Fixed latency ~45 ms. Skipped: FFT/AI voice models.
struct Psola {
    sr: f32,
    inb: Vec<f32>,
    out: Vec<f32>,
    t: i64,
    delay: i64,
    maxp: f32,
    period: f32,
    next_syn: f64,
    amark: f64,
    dec: Vec<f32>,
    diff: Vec<f32>,
}

impl Psola {
    fn new(sr: f32) -> Self {
        let maxp = (sr / 70.0).ceil(); // lowest pitch tracked: 70 Hz
        let maxl = (maxp / 2.0).ceil() as usize; // detection runs at half rate
        Self {
            sr, maxp,
            inb: vec![0.0; RING as usize],
            out: vec![0.0; RING as usize],
            t: 0,
            delay: (maxp * (1.75 + MAX_FORMANT)) as i64 + 4, // room for peak search + widest grain read
            period: sr / 100.0,
            next_syn: 0.0,
            amark: 0.0,
            dec: vec![0.0; maxl * 2],
            diff: vec![0.0; maxl + 1],
        }
    }

    fn read(&self, pos: f64) -> f32 {
        let i = pos.floor();
        let fr = (pos - i) as f32;
        let i = i as i64;
        let a = self.inb[i.rem_euclid(RING) as usize];
        a + (self.inb[(i + 1).rem_euclid(RING) as usize] - a) * fr
    }

    /// YIN pitch period in samples over the newest input, None when unvoiced or silent.
    fn detect(&mut self) -> Option<f32> {
        let (len, maxl) = (self.dec.len(), self.diff.len() - 1);
        let minl = (self.sr / 2.0 / 500.0) as usize;
        for j in 0..len {
            let p = self.t - 2 * (len - j) as i64;
            self.dec[j] = 0.5 * (self.inb[p.rem_euclid(RING) as usize] + self.inb[(p + 1).rem_euclid(RING) as usize]);
        }
        let d = &self.dec;
        if d.iter().map(|x| x * x).sum::<f32>() / (len as f32) < 1e-6 {
            return None;
        }
        let w = len - maxl;
        let mut run = 0.0;
        self.diff[0] = 1.0;
        for tau in 1..=maxl {
            let s: f32 = (0..w).map(|j| (d[j] - d[j + tau]).powi(2)).sum();
            run += s;
            self.diff[tau] = if run > 0.0 { s * tau as f32 / run } else { 1.0 };
        }
        // First dip near the deepest one: avoids locking onto formant ringing or octave errors.
        let best = self.diff[minl..maxl].iter().cloned().fold(f32::MAX, f32::min);
        if best > 0.35 {
            return None;
        }
        let mut tau = (minl..maxl).find(|&t| self.diff[t] < best + 0.03)?;
        while tau + 1 < maxl && self.diff[tau + 1] < self.diff[tau] {
            tau += 1;
        }
        let (a, b, c) = (self.diff[tau - 1], self.diff[tau], self.diff[tau + 1]);
        let den = a - 2.0 * b + c;
        let off = if den.abs() > 1e-9 { (0.5 * (a - c) / den).clamp(-1.0, 1.0) } else { 0.0 };
        Some(2.0 * (tau as f32 + off))
    }

    fn process(&mut self, x: f32, ratio: f32, formant: f32) -> f32 {
        let (ratio, formant) = (ratio.clamp(0.25, 4.0), formant.clamp(0.5, MAX_FORMANT) as f64);
        self.inb[self.t.rem_euclid(RING) as usize] = x;
        self.t += 1;
        if self.t % (self.sr / 100.0) as i64 == 0 {
            self.period = self.detect().unwrap_or(self.sr / 100.0);
        }
        let o = self.t - 1 - self.delay; // time of the sample leaving now
        let gain = 1.0 / ratio.max(1.0); // grains overlap `ratio` times when shifting up
        while self.next_syn <= (o as f64) + self.maxp as f64 + 1.0 {
            let (c, tp) = (self.next_syn, self.period as f64);
            while self.amark + tp / 2.0 < c {
                // Next mark one period on, snapped to the strongest peak nearby so grains centre on voice pulses.
                let guess = (self.amark + tp) as i64;
                let r = (tp / 4.0) as i64;
                self.amark = (guess - r..=guess + r)
                    .max_by(|&a, &b| self.inb[a.rem_euclid(RING) as usize].abs().total_cmp(&self.inb[b.rem_euclid(RING) as usize].abs()))
                    .unwrap() as f64;
            }
            for j in (c - tp).ceil() as i64..=(c + tp).floor() as i64 {
                let k = j as f64 - c;
                let w = 0.5 + 0.5 * (PI64 * k / tp).cos();
                self.out[j.rem_euclid(RING) as usize] += w as f32 * self.read(self.amark + k * formant) * gain;
            }
            self.next_syn += tp / ratio as f64;
        }
        let i = o.rem_euclid(RING) as usize;
        std::mem::take(&mut self.out[i])
    }
}

/// Freeverb-style room: 4 damped combs into 2 allpasses. `room` 0..1 sets decay length.
struct Reverb { combs: Vec<(Vec<f32>, usize, f32)>, alls: Vec<(Vec<f32>, usize)> }

impl Reverb {
    fn new(sr: f32) -> Self {
        let n = |ms: f32| vec![0.0; (ms * sr / 1000.0) as usize];
        Self {
            combs: [25.3, 26.9, 28.9, 30.7].iter().map(|&ms| (n(ms), 0, 0.0)).collect(),
            alls: [12.6, 10.0].iter().map(|&ms| (n(ms), 0)).collect(),
        }
    }

    fn run(&mut self, x: f32, room: f32) -> f32 {
        let fb = 0.7 + 0.28 * room.clamp(0.0, 1.0);
        let mut y = 0.0;
        for (buf, i, lp) in &mut self.combs {
            let d = buf[*i];
            *lp = d * 0.6 + *lp * 0.4; // damping: highs die first, like real rooms
            buf[*i] = x * 0.25 + *lp * fb;
            *i = (*i + 1) % buf.len();
            y += d;
        }
        for (buf, i) in &mut self.alls {
            let d = buf[*i];
            buf[*i] = y + d * 0.5;
            *i = (*i + 1) % buf.len();
            y = d - y * 0.5;
        }
        y
    }
}

/// Noise gate: mutes mic hiss between words. `threshold` is linear amplitude, 0 = off.
#[derive(Default)]
pub struct Gate { env: f32, gain: f32 }

impl Gate {
    pub fn run(&mut self, x: f32, threshold: f32, sr: f32) -> f32 {
        self.env = x.abs().max(self.env * (1.0 - 1.0 / (0.05 * sr))); // ~50 ms hold
        let target = if self.env >= threshold { 1.0 } else { 0.0 };
        let speed = if target > self.gain { 1.0 / (0.002 * sr) } else { 1.0 / (0.08 * sr) }; // fast open, soft close
        self.gain += (target - self.gain) * speed.min(1.0);
        x * self.gain
    }
}

/// Mono effect chain: pitch/formant (+wobble), ring mod, drive, echo, EQ, then bad-mic stage.
pub struct Effects {
    sr: f32,
    psola: Psola,
    lfo: f32,
    hp: Biquad,
    lp: Biquad,
    bell: Biquad,
    osc: f32,
    chorus: Vec<f32>,
    cw: usize,
    clfo: f32,
    echo: Vec<f32>,
    ew: usize,
    reverb: Reverb,
    held: f32,
    hold_n: usize,
    rng: u32,
    gap_left: usize,
    muted: bool,
}

impl Effects {
    pub fn new(sr: f32) -> Self {
        Self {
            sr,
            psola: Psola::new(sr),
            lfo: 0.0,
            hp: Biquad::default(), lp: Biquad::default(), bell: Biquad::default(),
            osc: 0.0,
            chorus: vec![0.0; (sr * 0.04) as usize],
            cw: 0,
            clfo: 0.0,
            echo: vec![0.0; (sr * 0.25) as usize],
            ew: 0,
            reverb: Reverb::new(sr),
            held: 0.0, hold_n: 0,
            rng: 0x1234_5678, gap_left: 0, muted: false,
        }
    }

    /// Uniform in [0, 1). xorshift: plenty for noise and dropout timing.
    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn process(&mut self, x: f32, p: &Params) -> f32 {
        self.lfo = (self.lfo + 5.5 / self.sr) % 1.0;
        let ratio = p.pitch * (1.0 + p.wobble * (2.0 * PI * self.lfo).sin());
        let mut y = self.psola.process(x, ratio, p.formant);

        self.osc = (self.osc + p.robot_hz / self.sr) % 1.0;
        y *= 1.0 - p.robot + p.robot * (2.0 * PI * self.osc).sin();

        if p.drive > 0.0 {
            let k = 1.0 + p.drive / 5.0;
            y = (y * k).tanh() / k.tanh();
        }

        if p.chorus > 0.0 {
            // Two copies on slowly swaying 10-20 ms delays: sounds like several voices at once.
            let n = self.chorus.len();
            self.chorus[self.cw] = y;
            self.clfo = (self.clfo + 0.9 / self.sr) % 1.0;
            let mut wet = 0.0;
            for off in [0.0, 0.37] {
                let ms = 15.0 + 5.0 * (2.0 * PI * (self.clfo + off)).sin();
                let pos = (self.cw as f32 - ms * self.sr / 1000.0 + n as f32) % n as f32;
                let (i, fr) = (pos as usize % n, pos.fract());
                wet += self.chorus[i] * (1.0 - fr) + self.chorus[(i + 1) % n] * fr;
            }
            self.cw = (self.cw + 1) % n;
            y = y * (1.0 - 0.3 * p.chorus) + wet * 0.5 * p.chorus;
        }

        let d = self.echo[self.ew];
        self.echo[self.ew] = y + d * p.echo;
        self.ew = (self.ew + 1) % self.echo.len();
        y += d * p.echo;

        if p.reverb > 0.0 {
            y = y * (1.0 - 0.4 * p.reverb) + self.reverb.run(y, p.room) * p.reverb;
        }

        if p.tone_db != 0.0 {
            y = self.bell.run(y, BELL, p.tone_hz, p.tone_db, self.sr);
        }
        y = self.hp.run(y, HIGHPASS, p.lowcut, 0.0, self.sr);
        y = self.lp.run(y, LOWPASS, p.highcut, 0.0, self.sr);

        // Bad mic: low sample rate, few bits, hiss, connection dropouts.
        if self.hold_n == 0 { self.held = y; }
        self.hold_n = (self.hold_n + 1) % (p.hold.round().max(1.0) as usize);
        y = self.held;
        if p.bits >= 1.0 {
            let q = 2f32.powf(p.bits - 1.0);
            y = (y * q).round() / q;
        }
        y += (self.rand() * 2.0 - 1.0) * p.noise;
        if p.dropout > 0.0 {
            if self.gap_left == 0 {
                self.muted = !self.muted && self.rand() < p.dropout * 0.5;
                let ms = if self.muted { 30.0 + self.rand() * 150.0 } else { 100.0 + self.rand() * 400.0 };
                self.gap_left = (ms / 1000.0 * self.sr) as usize;
            }
            self.gap_left -= 1;
            if self.muted { y = 0.0; }
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SR: f32 = 48000.0;

    fn run(params: Params, src: impl Fn(usize) -> f32) -> Vec<f32> {
        let mut fx = Effects::new(SR);
        let out: Vec<f32> = (0..48000).map(|i| fx.process(src(i), &params)).collect();
        out[12000..].to_vec()
    }

    fn mag(d: &[f32], f: f32) -> f64 {
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, &s) in d.iter().enumerate() {
            let a = 2.0 * PI64 * f as f64 * i as f64 / SR as f64;
            re += s as f64 * a.cos();
            im += s as f64 * a.sin();
        }
        re * re + im * im
    }

    fn rms(d: &[f32]) -> f32 {
        (d.iter().map(|x| x * x).sum::<f32>() / d.len() as f32).sqrt()
    }

    /// Vowel-like test signal: impulse train at `f0` through a 1 kHz resonance.
    /// `r` sets resonance width: 0.995 narrow, 0.97 wide like a real vowel.
    fn buzz(f0: f32, r: f32) -> Vec<f32> {
        let mut y = [0.0f32; 2];
        let (w, step) = (2.0 * PI * 1000.0 / SR, (SR / f0) as usize);
        (0..48000)
            .map(|i| {
                let v = if i % step == 0 { 0.01 } else { 0.0 } + 2.0 * r * w.cos() * y[0] - r * r * y[1];
                y = [v, y[0]];
                v
            })
            .collect()
    }

    #[test]
    fn pitch_shift_hits_target() {
        let src = buzz(200.0, 0.97);
        for ratio in [0.5, 0.62, 1.0, 1.65, 2.0] {
            let d = run(Params { pitch: ratio, ..N }, |i| src[i]);
            // Output harmonics must sit on the new pitch grid, not between its lines.
            let f = 200.0 * ratio;
            let on: f64 = (1..10).map(|k| mag(&d, k as f32 * f)).sum();
            let off: f64 = (1..10).map(|k| mag(&d, (k as f32 + 0.5) * f)).sum();
            assert!(on > off * 10.0, "ratio {ratio}: not periodic at {f} Hz ({on:.0} vs {off:.0})");
            let level = rms(&d) / rms(&src[12000..]);
            assert!((0.5..1.6).contains(&level), "ratio {ratio}: level {level}");
        }
    }

    /// 100 Hz buzz through a 1 kHz resonance, like a vowel. Formant shift must move the
    /// loudest harmonic while harmonics stay on the (unchanged) pitch grid.
    #[test]
    fn formant_moves_independently_of_pitch() {
        let src = buzz(100.0, 0.995);
        for (formant, want) in [(1.0, 1000.0), (1.3, 1300.0), (0.8, 800.0)] {
            let d = run(Params { formant, ..N }, |i| src[i]);
            let loudest = (2..30).map(|h| h as f32 * 100.0).max_by(|&a, &b| mag(&d, a).total_cmp(&mag(&d, b))).unwrap();
            assert!((loudest - want).abs() <= 100.0, "formant {formant}: loudest harmonic {loudest} Hz");
            let on_grid = mag(&d, 500.0) + mag(&d, 600.0);
            let off_grid = mag(&d, 550.0) + mag(&d, 650.0);
            assert!(on_grid > off_grid * 10.0, "formant {formant}: pitch grid lost");
        }
    }

    #[test]
    fn presets_stay_bounded() {
        for (_, name, params) in PRESETS {
            let d = run(*params, |i| (i as f32 * 0.05).sin() * 0.8);
            assert!(d.iter().all(|y| y.is_finite() && y.abs() < 4.0), "{name} blew up");
        }
    }

    #[test]
    fn reverb_rings_on_and_decays() {
        let p = Params { reverb: 0.6, room: 0.9, ..N };
        let mut fx = Effects::new(SR);
        let out: Vec<f32> = (0..96000).map(|i| fx.process(if i < 4800 { (i as f32 * 0.1).sin() * 0.5 } else { 0.0 }, &p)).collect();
        let tail = rms(&out[12000..16800]);
        assert!(tail > 1e-3, "no reverb tail: {tail}");
        assert!(rms(&out[90000..]) < tail * 0.05, "reverb never dies down");
    }

    #[test]
    fn gate_mutes_hiss_and_passes_speech() {
        let mut g = Gate::default();
        let hiss: Vec<f32> = (0..4800).map(|i| g.run(if i % 2 == 0 { 0.002 } else { -0.002 }, 0.01, SR)).collect();
        assert!(rms(&hiss[2400..]) < 1e-4, "hiss leaked");
        let talk: Vec<f32> = (0..4800).map(|i| g.run((i as f32 * 0.05).sin() * 0.3, 0.01, SR)).collect();
        assert!(rms(&talk[480..]) > 0.2, "speech gated");
    }

    #[test]
    fn bad_mic_crushes_and_drops() {
        let p = Params { bits: 3.0, dropout: 1.0, ..N };
        let mut fx = Effects::new(SR);
        let out: Vec<f32> = (0..96000).map(|i| fx.process((i as f32 * 0.01).sin() * 0.8, &p)).collect();
        let mut levels: Vec<i32> = out.iter().map(|y| (y * 1000.0) as i32).collect();
        levels.sort();
        levels.dedup();
        assert!(levels.len() <= 9, "3-bit output had {} levels", levels.len());
        let silent = out.windows(1440).step_by(1440).filter(|w| w.iter().all(|&y| y == 0.0)).count();
        assert!(silent > 0, "dropout never muted");
    }
}
