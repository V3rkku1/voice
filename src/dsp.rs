use std::f32::consts::PI;

#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Params {
    pub pitch: f32,
    pub robot: f32,
    pub robot_hz: f32,
    pub echo: f32,
    pub drive: f32,
    pub lowcut: f32,
    pub highcut: f32,
}

const fn p(pitch: f32, robot: f32, robot_hz: f32, echo: f32, drive: f32, lowcut: f32, highcut: f32) -> Params {
    Params { pitch, robot, robot_hz, echo, drive, lowcut, highcut }
}

pub const PRESETS: [(&str, Params); 8] = [
    ("🙂 Normal", p(1.0, 0.0, 50.0, 0.0, 0.0, 20.0, 20000.0)),
    ("🐿 Chipmunk", p(1.8, 0.0, 50.0, 0.0, 0.0, 20.0, 20000.0)),
    ("🐻 Deep", p(0.65, 0.0, 50.0, 0.0, 0.0, 20.0, 20000.0)),
    ("🤖 Robot", p(1.0, 1.0, 50.0, 0.2, 10.0, 20.0, 20000.0)),
    ("👽 Alien", p(1.3, 0.6, 130.0, 0.4, 0.0, 20.0, 20000.0)),
    ("👹 Monster", p(0.55, 0.3, 30.0, 0.1, 40.0, 20.0, 20000.0)),
    ("📻 Radio", p(1.0, 0.0, 50.0, 0.0, 30.0, 500.0, 3000.0)),
    ("🦇 Cave", p(0.9, 0.0, 50.0, 0.7, 0.0, 20.0, 6000.0)),
];

impl Default for Params {
    fn default() -> Self { PRESETS[0].1 }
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

/// Mono effect chain: pitch shift, low cut, high cut, ring mod, drive, echo.
pub struct Effects {
    sr: f32,
    win: f32,
    buf: Vec<f32>,
    w: usize,
    ph: f32,
    hp: Biquad,
    lp: Biquad,
    osc: f32,
    echo: Vec<f32>,
    ew: usize,
}

impl Effects {
    pub fn new(sr: f32) -> Self {
        let win = (sr * 0.043).round(); // ~43 ms grain
        Self {
            sr, win,
            buf: vec![0.0; win as usize * 2],
            w: 0, ph: 0.0,
            hp: Biquad::default(), lp: Biquad::default(),
            osc: 0.0,
            echo: vec![0.0; (sr * 0.25) as usize],
            ew: 0,
        }
    }

    pub fn process(&mut self, x: f32, p: &Params) -> f32 {
        // Pitch: two taps sweep through a delay line, crossfaded with sin² windows (Doppler method).
        let n = self.buf.len();
        self.buf[self.w] = x;
        self.ph = (self.ph + (1.0 - p.pitch) / self.win + 1.0).rem_euclid(1.0);
        let mut y = 0.0;
        for off in [0.0, 0.5] {
            let f = (self.ph + off) % 1.0;
            let pos = (self.w as f32 - f * self.win + n as f32) % n as f32;
            let (i, fr) = (pos as usize % n, pos.fract());
            y += (self.buf[i] * (1.0 - fr) + self.buf[(i + 1) % n] * fr) * (PI * f).sin().powi(2);
        }
        self.w = (self.w + 1) % n;

        y = self.hp.run(y, p.lowcut, self.sr, true);
        y = self.lp.run(y, p.highcut, self.sr, false);

        self.osc = (self.osc + p.robot_hz / self.sr) % 1.0;
        y *= 1.0 - p.robot + p.robot * (2.0 * PI * self.osc).sin();

        if p.drive > 0.0 {
            let k = 1.0 + p.drive / 5.0;
            y = (y * k).tanh() / k.tanh();
        }

        let d = self.echo[self.ew];
        self.echo[self.ew] = y + d * p.echo;
        self.ew = (self.ew + 1) % self.echo.len();
        y + d * p.echo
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
            let hz = peak_hz(Params { pitch: ratio, ..PRESETS[0].1 });
            assert!((hz - 440.0 * ratio).abs() <= 440.0 * ratio * 0.06, "ratio {ratio}: {hz} Hz");
        }
    }

    #[test]
    fn presets_stay_bounded() {
        for (name, params) in PRESETS {
            let mut fx = Effects::new(48000.0);
            for i in 0..48000 {
                let y = fx.process((i as f32 * 0.05).sin() * 0.8, &params);
                assert!(y.is_finite() && y.abs() < 4.0, "{name} blew up: {y}");
            }
        }
    }
}
