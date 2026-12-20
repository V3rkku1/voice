use std::f32::consts::PI;

#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)] // settings saved by older versions still load
pub struct Params {
    pub pitch: f32,
    pub wobble: f32,
    pub robot: f32,
    pub robot_hz: f32,
    pub echo: f32,
    pub drive: f32,
    pub lowcut: f32,
    pub highcut: f32,
    pub hold: f32,
    pub bits: f32,
    pub noise: f32,
    pub dropout: f32,
}

const N: Params = Params {
    pitch: 1.0, wobble: 0.0, robot: 0.0, robot_hz: 50.0, echo: 0.0, drive: 0.0,
    lowcut: 20.0, highcut: 20000.0, hold: 1.0, bits: 0.0, noise: 0.0, dropout: 0.0,
};

/// (group, "emoji name", params)
pub const PRESETS: [(&str, &str, Params); 24] = [
    ("Fun", "🙂 Normal", N),
    ("Fun", "🐿 Chipmunk", Params { pitch: 1.8, ..N }),
    ("Fun", "🐻 Deep", Params { pitch: 0.65, ..N }),
    ("Fun", "🤖 Robot", Params { robot: 1.0, echo: 0.2, drive: 10.0, ..N }),
    ("Fun", "👽 Alien", Params { pitch: 1.3, robot: 0.6, robot_hz: 130.0, echo: 0.4, ..N }),
    ("Fun", "👾 Monster", Params { pitch: 0.55, robot: 0.3, robot_hz: 30.0, echo: 0.1, drive: 40.0, ..N }),
    ("Fun", "🦇 Cave", Params { pitch: 0.9, echo: 0.7, highcut: 6000.0, ..N }),
    ("Fun", "🌊 Underwater", Params { wobble: 0.03, echo: 0.3, highcut: 600.0, ..N }),
    ("Bad mic", "🎧 Cheap mic", Params { lowcut: 300.0, highcut: 4000.0, bits: 8.0, noise: 0.01, drive: 20.0, ..N }),
    ("Bad mic", "🥔 Potato mic", Params { lowcut: 400.0, highcut: 2500.0, hold: 8.0, bits: 4.0, noise: 0.02, drive: 50.0, ..N }),
    ("Bad mic", "☎ Phone", Params { lowcut: 300.0, highcut: 3400.0, hold: 6.0, bits: 8.0, noise: 0.005, ..N }),
    ("Bad mic", "📟 Walkie-talkie", Params { lowcut: 500.0, highcut: 2800.0, drive: 60.0, noise: 0.03, ..N }),
    ("Bad mic", "📶 Laggy", Params { lowcut: 200.0, highcut: 5000.0, hold: 3.0, bits: 6.0, dropout: 0.5, ..N }),
    ("Bad mic", "📻 Radio", Params { lowcut: 500.0, highcut: 3000.0, drive: 30.0, noise: 0.01, ..N }),
    ("Bad mic", "📢 Megaphone", Params { lowcut: 600.0, highcut: 3500.0, drive: 80.0, echo: 0.1, ..N }),
    ("Bad mic", "🔊 Too loud", Params { drive: 100.0, bits: 6.0, lowcut: 150.0, ..N }),
    ("Characters", "😈 Villain", Params { pitch: 0.6, robot: 0.15, robot_hz: 30.0, echo: 0.15, drive: 15.0, lowcut: 60.0, ..N }),
    ("Characters", "👻 Ghost", Params { pitch: 1.1, wobble: 0.04, echo: 0.6, highcut: 5000.0, ..N }),
    ("Characters", "👴 Old man", Params { pitch: 0.9, wobble: 0.03, highcut: 6000.0, ..N }),
    ("Characters", "👶 Kid", Params { pitch: 1.4, ..N }),
    ("Characters", "👹 Demon", Params { pitch: 0.5, robot: 0.2, robot_hz: 20.0, drive: 70.0, echo: 0.2, ..N }),
    ("Characters", "💀 Zombie", Params { pitch: 0.75, wobble: 0.06, drive: 30.0, highcut: 3500.0, ..N }),
    ("Characters", "✨ Fairy", Params { pitch: 1.6, echo: 0.3, highcut: 12000.0, ..N }),
    ("Characters", "🏔 Giant", Params { pitch: 0.5, echo: 0.3, lowcut: 40.0, ..N }),
];

impl Default for Params {
    fn default() -> Self { N }
}

/// RBJ biquad, Q = 0.707. Coefficients recomputed only when the cutoff changes.
#[derive(Default)]
struct Biquad { f: f32, b: [f32; 3], a: [f32; 2], x: [f32; 2], y: [f32; 2] }

impl Biquad {
    fn run(&mut self, x: f32, f: f32, sr: f32, high: bool) -> f32 {
        if f != self.f {
            self.f = f;
            let w = 2.0 * PI * f.min(sr * 0.45) / sr;
            let (c, alpha) = (w.cos(), w.sin() / (2.0 * 0.707));
            let a0 = 1.0 + alpha;
            let s = if high { -1.0 } else { 1.0 };
            let b0 = (1.0 - s * c) / 2.0 / a0;
            self.b = [b0, s * 2.0 * b0, b0];
            self.a = [-2.0 * c / a0, (1.0 - alpha) / a0];
        }
        let y = self.b[0] * x + self.b[1] * self.x[0] + self.b[2] * self.x[1] - self.a[0] * self.y[0] - self.a[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

/// Mono effect chain: pitch (+wobble), ring mod, drive, echo, low/high cut, then bad-mic stage.
pub struct Effects {
    sr: f32,
    win: f32,
    buf: Vec<f32>,
    w: usize,
    ph: f32,
    lfo: f32,
    hp: Biquad,
    lp: Biquad,
    osc: f32,
    echo: Vec<f32>,
    ew: usize,
    held: f32,
    hold_n: usize,
    rng: u32,
    gap_left: usize,
    muted: bool,
}

impl Effects {
    pub fn new(sr: f32) -> Self {
        let win = (sr * 0.043).round(); // ~43 ms grain
        Self {
            sr, win,
            buf: vec![0.0; win as usize * 2],
            w: 0, ph: 0.0, lfo: 0.0,
            hp: Biquad::default(), lp: Biquad::default(),
            osc: 0.0,
            echo: vec![0.0; (sr * 0.25) as usize],
            ew: 0,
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
        // Pitch: two taps sweep through a delay line, crossfaded with sin² windows (Doppler method).
        self.lfo = (self.lfo + 5.5 / self.sr) % 1.0;
        let ratio = p.pitch * (1.0 + p.wobble * (2.0 * PI * self.lfo).sin());
        let n = self.buf.len();
        self.buf[self.w] = x;
        self.ph = (self.ph + (1.0 - ratio) / self.win + 1.0).rem_euclid(1.0);
        let mut y = 0.0;
        for off in [0.0, 0.5] {
            let f = (self.ph + off) % 1.0;
            let pos = (self.w as f32 - f * self.win + n as f32) % n as f32;
            let (i, fr) = (pos as usize % n, pos.fract());
            y += (self.buf[i] * (1.0 - fr) + self.buf[(i + 1) % n] * fr) * (PI * f).sin().powi(2);
        }
        self.w = (self.w + 1) % n;

        self.osc = (self.osc + p.robot_hz / self.sr) % 1.0;
        y *= 1.0 - p.robot + p.robot * (2.0 * PI * self.osc).sin();

        if p.drive > 0.0 {
            let k = 1.0 + p.drive / 5.0;
            y = (y * k).tanh() / k.tanh();
        }

        let d = self.echo[self.ew];
        self.echo[self.ew] = y + d * p.echo;
        self.ew = (self.ew + 1) % self.echo.len();
        y += d * p.echo;

        y = self.hp.run(y, p.lowcut, self.sr, true);
        y = self.lp.run(y, p.highcut, self.sr, false);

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

    /// Strongest frequency (1 Hz steps) of a 440 Hz sine run through the chain.
    fn peak_hz(params: Params) -> f32 {
        let sr = 48000.0;
        let mut fx = Effects::new(sr);
        let out: Vec<f32> = (0..48000).map(|i| fx.process((2.0 * PI * 440.0 * i as f32 / sr).sin(), &params)).collect();
        let d = &out[12000..];
        (100..1000)
            .map(|f| {
                let (mut re, mut im) = (0.0f64, 0.0f64);
                for (i, &s) in d.iter().enumerate() {
                    let a = 2.0 * std::f64::consts::PI * f as f64 * i as f64 / sr as f64;
                    re += s as f64 * a.cos();
                    im += s as f64 * a.sin();
                }
                (f as f32, re * re + im * im)
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
            .0
    }

    #[test]
    fn pitch_shift_hits_target() {
        // Crossfaded taps put symmetric sidebands ~10-25 Hz around the target, so allow 6%.
        for ratio in [0.5, 0.65, 1.0, 1.5, 2.0] {
            let hz = peak_hz(Params { pitch: ratio, ..N });
            assert!((hz - 440.0 * ratio).abs() <= 440.0 * ratio * 0.06, "ratio {ratio}: {hz} Hz");
        }
    }

    #[test]
    fn presets_stay_bounded() {
        for (_, name, params) in PRESETS {
            let mut fx = Effects::new(48000.0);
            for i in 0..48000 {
                let y = fx.process((i as f32 * 0.05).sin() * 0.8, &params);
                assert!(y.is_finite() && y.abs() < 4.0, "{name} blew up: {y}");
            }
        }
    }

    #[test]
    fn bad_mic_crushes_and_drops() {
        let p = Params { bits: 3.0, dropout: 1.0, ..N };
        let mut fx = Effects::new(48000.0);
        let out: Vec<f32> = (0..96000).map(|i| fx.process((i as f32 * 0.01).sin() * 0.8, &p)).collect();
        let mut levels: Vec<i32> = out.iter().map(|y| (y * 1000.0) as i32).collect();
        levels.sort();
        levels.dedup();
        assert!(levels.len() <= 9, "3-bit output had {} levels", levels.len());
        let silent = out.windows(1440).step_by(1440).filter(|w| w.iter().all(|&y| y == 0.0)).count();
        assert!(silent > 0, "dropout never muted");
    }
}
