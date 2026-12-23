use std::f32::consts::PI;
use std::f64::consts::PI as PI64;
use deep_filter_rt::tract::DfTract;
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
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
    pub mix: f32,
}

const N: Params = Params {
    pitch: 1.0, formant: 1.0, wobble: 0.0, robot: 0.0, robot_hz: 50.0, echo: 0.0, chorus: 0.0, reverb: 0.0, room: 0.5, drive: 0.0,
    tone_hz: 1000.0, tone_db: 0.0, lowcut: 20.0, highcut: 20000.0,
    hold: 1.0, bits: 0.0, noise: 0.0, dropout: 0.0, mix: 1.0,
};

pub const GROUPS: &[&str] = &["Realistic", "Characters", "Anime", "Gaming", "Movie & TV", "Creatures", "Sci-fi", "Fun", "Holiday", "Places", "Retro", "Bad mic"];

/// (group, "emoji name", params). Character presets are generic style-alikes, not copies of real voices.
pub const PRESETS: &[(&str, &str, Params)] = &[
    ("Realistic", "Woman", Params { pitch: 1.65, formant: 1.18, ..N }),
    ("Realistic", "Man", Params { pitch: 0.62, formant: 0.86, ..N }),
    ("Realistic", "Girl", Params { pitch: 1.9, formant: 1.3, ..N }),
    ("Realistic", "Boy", Params { pitch: 1.45, formant: 1.2, ..N }),
    ("Realistic", "Teen girl", Params { pitch: 1.75, formant: 1.22, ..N }),
    ("Realistic", "Teen boy", Params { pitch: 1.2, formant: 1.08, ..N }),
    ("Realistic", "Old woman", Params { pitch: 1.5, formant: 1.12, wobble: 0.025, highcut: 7000.0, ..N }),
    ("Realistic", "Old man", Params { pitch: 0.85, formant: 0.93, wobble: 0.03, highcut: 6000.0, ..N }),
    ("Realistic", "Deep host", Params { pitch: 0.85, formant: 0.95, tone_hz: 120.0, tone_db: 4.0, drive: 8.0, ..N }),
    ("Realistic", "Soft woman", Params { pitch: 1.55, formant: 1.15, tone_hz: 3000.0, tone_db: -3.0, highcut: 9000.0, ..N }),
    ("Realistic", "Baritone", Params { pitch: 0.7, formant: 0.9, tone_hz: 150.0, tone_db: 2.0, ..N }),
    ("Realistic", "Bright woman", Params { pitch: 1.7, formant: 1.2, lowcut: 120.0, tone_hz: 3000.0, tone_db: 3.0, ..N }),
    ("Realistic", "Husky woman", Params { pitch: 1.45, formant: 1.1, drive: 12.0, tone_hz: 400.0, tone_db: 3.0, ..N }),
    ("Characters", "Sponge", Params { pitch: 1.4, formant: 1.25, wobble: 0.01, tone_hz: 1500.0, tone_db: 8.0, lowcut: 200.0, ..N }),
    ("Characters", "Duck", Params { pitch: 1.15, formant: 1.7, robot: 0.2, robot_hz: 60.0, drive: 20.0, tone_hz: 2000.0, tone_db: 10.0, lowcut: 500.0, ..N }),
    ("Characters", "Cartoon mouse", Params { pitch: 1.9, formant: 1.7, tone_hz: 3000.0, tone_db: 4.0, ..N }),
    ("Characters", "Dark lord", Params { pitch: 0.75, formant: 0.8, robot: 0.1, robot_hz: 40.0, drive: 25.0, tone_hz: 800.0, tone_db: 6.0, lowcut: 80.0, reverb: 0.15, room: 0.3, ..N }),
    ("Characters", "Trailer guy", Params { pitch: 0.78, formant: 0.9, drive: 15.0, reverb: 0.25, room: 0.7, tone_hz: 100.0, tone_db: 6.0, ..N }),
    ("Characters", "Narrator", Params { pitch: 0.92, formant: 0.97, reverb: 0.15, room: 0.3, tone_hz: 150.0, tone_db: 3.0, ..N }),
    ("Characters", "Superhero", Params { pitch: 0.8, formant: 0.9, drive: 10.0, reverb: 0.2, room: 0.6, tone_hz: 200.0, tone_db: 4.0, ..N }),
    ("Characters", "Villain", Params { pitch: 0.6, formant: 0.7, robot: 0.15, robot_hz: 30.0, reverb: 0.3, room: 0.7, drive: 15.0, lowcut: 60.0, ..N }),
    ("Characters", "Butler bot", Params { pitch: 1.05, formant: 1.1, robot: 0.35, robot_hz: 90.0, tone_hz: 2500.0, tone_db: 6.0, highcut: 8000.0, ..N }),
    ("Characters", "Pirate", Params { pitch: 0.85, formant: 0.92, drive: 20.0, wobble: 0.01, tone_hz: 300.0, tone_db: 4.0, ..N }),
    ("Characters", "Ghost", Params { pitch: 1.1, formant: 1.05, wobble: 0.04, reverb: 0.6, room: 0.9, highcut: 5000.0, ..N }),
    ("Characters", "Fairy", Params { pitch: 1.6, formant: 1.5, chorus: 0.5, reverb: 0.3, room: 0.6, highcut: 12000.0, ..N }),
    ("Anime", "Anime hero", Params { pitch: 1.15, formant: 1.08, drive: 5.0, tone_hz: 2500.0, tone_db: 4.0, ..N }),
    ("Anime", "Fire-fist brother", Params { pitch: 0.95, formant: 0.98, drive: 8.0, tone_hz: 200.0, tone_db: 3.0, reverb: 0.1, room: 0.3, ..N }),
    ("Anime", "Swordsman", Params { pitch: 0.75, formant: 0.88, tone_hz: 150.0, tone_db: 4.0, ..N }),
    ("Anime", "Kawaii girl", Params { pitch: 1.95, formant: 1.35, tone_hz: 3500.0, tone_db: 3.0, ..N }),
    ("Anime", "Tsundere", Params { pitch: 1.7, formant: 1.25, drive: 5.0, ..N }),
    ("Anime", "Sensei", Params { pitch: 0.8, formant: 0.9, wobble: 0.01, reverb: 0.15, room: 0.4, ..N }),
    ("Anime", "Cool rival", Params { pitch: 0.9, formant: 0.95, tone_hz: 3000.0, tone_db: -2.0, highcut: 9000.0, ..N }),
    ("Anime", "Demon king", Params { pitch: 0.55, formant: 0.65, drive: 25.0, reverb: 0.4, room: 0.9, ..N }),
    ("Anime", "Mascot", Params { pitch: 2.0, formant: 1.8, tone_hz: 2500.0, tone_db: 5.0, ..N }),
    ("Anime", "Episode narrator", Params { pitch: 0.9, formant: 0.95, reverb: 0.2, room: 0.5, tone_hz: 120.0, tone_db: 4.0, ..N }),
    ("Gaming", "Tactical duelist", Params { pitch: 1.6, formant: 1.2, tone_hz: 3000.0, tone_db: 2.0, lowcut: 150.0, ..N }),
    ("Gaming", "Calm sentinel", Params { pitch: 0.85, formant: 0.93, reverb: 0.1, room: 0.2, ..N }),
    ("Gaming", "Toxic controller", Params { pitch: 0.8, formant: 0.85, drive: 20.0, tone_hz: 900.0, tone_db: 4.0, ..N }),
    ("Gaming", "CT radio", Params { pitch: 0.9, formant: 0.95, lowcut: 400.0, highcut: 3200.0, drive: 25.0, noise: 0.008, ..N }),
    ("Gaming", "T radio", Params { pitch: 0.8, formant: 0.9, lowcut: 350.0, highcut: 3000.0, drive: 40.0, noise: 0.012, ..N }),
    ("Gaming", "Arena announcer", Params { pitch: 0.85, formant: 0.95, reverb: 0.5, room: 0.9, echo: 0.15, drive: 12.0, lowcut: 120.0, ..N }),
    ("Gaming", "Raid boss", Params { pitch: 0.45, formant: 0.55, robot: 0.15, robot_hz: 30.0, drive: 50.0, reverb: 0.35, room: 0.8, ..N }),
    ("Gaming", "NPC merchant", Params { pitch: 1.1, formant: 1.05, wobble: 0.015, tone_hz: 1200.0, tone_db: 5.0, ..N }),
    ("Gaming", "Space marine", Params { pitch: 0.8, formant: 0.88, robot: 0.1, robot_hz: 60.0, drive: 20.0, tone_hz: 1000.0, tone_db: 4.0, lowcut: 200.0, highcut: 6000.0, ..N }),
    ("Gaming", "Hologram AI", Params { pitch: 1.05, formant: 1.05, chorus: 0.6, robot: 0.2, robot_hz: 100.0, reverb: 0.2, ..N }),
    ("Gaming", "8-bit hero", Params { pitch: 1.3, formant: 1.2, hold: 6.0, bits: 5.0, ..N }),
    ("Gaming", "Horde mutant", Params { pitch: 0.6, formant: 0.7, wobble: 0.05, drive: 60.0, highcut: 4000.0, ..N }),
    ("Movie & TV", "Wizard", Params { pitch: 0.8, formant: 0.9, wobble: 0.015, reverb: 0.3, room: 0.7, ..N }),
    ("Movie & TV", "Knight", Params { pitch: 0.85, formant: 0.92, robot: 0.05, robot_hz: 40.0, tone_hz: 1000.0, tone_db: 4.0, reverb: 0.1, ..N }),
    ("Movie & TV", "King", Params { pitch: 0.7, formant: 0.85, reverb: 0.35, room: 0.8, tone_hz: 120.0, tone_db: 3.0, ..N }),
    ("Movie & TV", "Queen", Params { pitch: 1.4, formant: 1.1, reverb: 0.3, room: 0.8, ..N }),
    ("Movie & TV", "Witch", Params { pitch: 1.45, formant: 1.2, wobble: 0.03, drive: 20.0, tone_hz: 2500.0, tone_db: 4.0, ..N }),
    ("Movie & TV", "Detective", Params { pitch: 0.8, formant: 0.9, drive: 10.0, tone_hz: 200.0, tone_db: 3.0, highcut: 8000.0, ..N }),
    ("Movie & TV", "Cowboy", Params { pitch: 0.82, formant: 0.92, drive: 15.0, tone_hz: 300.0, tone_db: 3.0, ..N }),
    ("Movie & TV", "Mad scientist", Params { pitch: 1.25, formant: 1.1, wobble: 0.03, drive: 10.0, ..N }),
    ("Movie & TV", "News anchor", Params { pitch: 0.95, formant: 0.98, tone_hz: 150.0, tone_db: 3.0, reverb: 0.05, room: 0.2, ..N }),
    ("Movie & TV", "Sports commentator", Params { drive: 15.0, lowcut: 250.0, highcut: 6000.0, reverb: 0.2, room: 0.8, ..N }),
    ("Movie & TV", "Drill sergeant", Params { pitch: 0.85, formant: 0.95, drive: 35.0, tone_hz: 1500.0, tone_db: 4.0, ..N }),
    ("Movie & TV", "Pilot announcement", Params { lowcut: 300.0, highcut: 4000.0, drive: 10.0, noise: 0.004, reverb: 0.15, room: 0.4, ..N }),
    ("Movie & TV", "Subway announcer", Params { lowcut: 400.0, highcut: 3500.0, drive: 15.0, reverb: 0.5, room: 0.9, ..N }),
    ("Movie & TV", "Anonymous caller", Params { pitch: 0.7, formant: 0.75, robot: 0.1, robot_hz: 30.0, ..N }),
    ("Sci-fi", "Android", Params { robot: 0.4, robot_hz: 140.0, chorus: 0.3, ..N }),
    ("Sci-fi", "Starship computer", Params { pitch: 1.05, chorus: 0.3, reverb: 0.25, room: 0.6, tone_hz: 2500.0, tone_db: 3.0, highcut: 9000.0, ..N }),
    ("Sci-fi", "Alien queen", Params { pitch: 1.3, formant: 1.15, robot: 0.2, robot_hz: 80.0, chorus: 0.5, reverb: 0.35, ..N }),
    ("Sci-fi", "Time traveler", Params { wobble: 0.05, echo: 0.4, chorus: 0.4, ..N }),
    ("Sci-fi", "Mech pilot", Params { robot: 0.1, robot_hz: 50.0, drive: 15.0, lowcut: 300.0, highcut: 5000.0, noise: 0.005, ..N }),
    ("Sci-fi", "UFO", Params { pitch: 1.5, formant: 1.4, robot: 0.7, robot_hz: 30.0, echo: 0.3, ..N }),
    ("Sci-fi", "Cosmic entity", Params { pitch: 0.5, formant: 0.6, chorus: 0.8, reverb: 0.6, room: 0.95, ..N }),
    ("Sci-fi", "Low battery bot", Params { pitch: 0.7, formant: 0.8, robot: 0.8, robot_hz: 25.0, wobble: 0.06, bits: 6.0, ..N }),
    ("Holiday", "Santa", Params { pitch: 0.72, formant: 0.85, reverb: 0.15, room: 0.4, tone_hz: 200.0, tone_db: 3.0, ..N }),
    ("Holiday", "Elf helper", Params { pitch: 1.7, formant: 1.45, chorus: 0.2, ..N }),
    ("Holiday", "Pumpkin", Params { pitch: 0.6, formant: 0.7, wobble: 0.03, drive: 20.0, reverb: 0.4, room: 0.7, ..N }),
    ("Holiday", "Snowman", Params { formant: 1.15, tone_hz: 600.0, tone_db: -4.0, highcut: 5000.0, ..N }),
    ("Holiday", "Bunny", Params { pitch: 1.85, formant: 1.6, ..N }),
    ("Retro", "VHS tape", Params { wobble: 0.015, highcut: 6000.0, noise: 0.006, drive: 10.0, ..N }),
    ("Retro", "1920s gramophone", Params { lowcut: 600.0, highcut: 3000.0, noise: 0.015, bits: 8.0, wobble: 0.01, ..N }),
    ("Retro", "Old TV", Params { lowcut: 250.0, highcut: 5000.0, noise: 0.01, drive: 15.0, ..N }),
    ("Retro", "Old movie", Params { lowcut: 300.0, highcut: 4500.0, noise: 0.008, wobble: 0.008, ..N }),
    ("Retro", "Intercom", Params { lowcut: 500.0, highcut: 3000.0, drive: 30.0, reverb: 0.2, room: 0.3, ..N }),
    ("Retro", "Drive-thru speaker", Params { lowcut: 700.0, highcut: 2800.0, drive: 70.0, noise: 0.03, dropout: 0.15, ..N }),
    ("Creatures", "Demon", Params { pitch: 0.5, formant: 0.6, robot: 0.2, robot_hz: 20.0, drive: 70.0, reverb: 0.3, room: 0.8, ..N }),
    ("Creatures", "Dragon", Params { pitch: 0.45, formant: 0.55, robot: 0.1, robot_hz: 25.0, drive: 60.0, reverb: 0.3, room: 0.8, ..N }),
    ("Creatures", "Zombie", Params { pitch: 0.75, formant: 0.8, wobble: 0.06, drive: 30.0, highcut: 3500.0, ..N }),
    ("Creatures", "Giant", Params { pitch: 0.5, formant: 0.6, reverb: 0.3, room: 0.8, lowcut: 40.0, ..N }),
    ("Creatures", "Orc", Params { pitch: 0.6, formant: 0.68, drive: 45.0, tone_hz: 300.0, tone_db: 5.0, ..N }),
    ("Creatures", "Goblin", Params { pitch: 1.5, formant: 1.35, drive: 35.0, tone_hz: 2500.0, tone_db: 6.0, ..N }),
    ("Creatures", "Troll", Params { pitch: 0.5, formant: 0.65, drive: 20.0, wobble: 0.02, ..N }),
    ("Creatures", "Werewolf", Params { pitch: 0.7, formant: 0.75, drive: 55.0, wobble: 0.04, ..N }),
    ("Creatures", "Vampire", Params { pitch: 0.85, formant: 0.9, reverb: 0.35, room: 0.6, tone_hz: 3000.0, tone_db: 3.0, ..N }),
    ("Creatures", "Gremlin", Params { pitch: 1.5, formant: 1.4, wobble: 0.05, drive: 50.0, ..N }),
    ("Creatures", "Alien", Params { pitch: 1.3, formant: 1.3, robot: 0.6, robot_hz: 130.0, echo: 0.4, ..N }),
    ("Creatures", "Insect", Params { pitch: 1.7, formant: 1.6, robot: 0.6, robot_hz: 180.0, ..N }),
    ("Fun", "Normal", N),
    ("Fun", "Chipmunk", Params { pitch: 1.8, formant: 1.8, ..N }),
    ("Fun", "Helium", Params { pitch: 2.0, formant: 1.5, ..N }),
    ("Fun", "Deep", Params { pitch: 0.65, formant: 0.75, ..N }),
    ("Fun", "Slow-mo", Params { pitch: 0.55, formant: 0.55, ..N }),
    ("Fun", "Robot", Params { robot: 1.0, echo: 0.2, drive: 10.0, ..N }),
    ("Fun", "Cyborg", Params { pitch: 0.9, formant: 0.95, robot: 0.5, robot_hz: 70.0, chorus: 0.5, ..N }),
    ("Fun", "Choir", Params { chorus: 1.0, reverb: 0.4, room: 0.7, ..N }),
    ("Fun", "Monster", Params { pitch: 0.55, formant: 0.6, robot: 0.3, robot_hz: 30.0, echo: 0.1, drive: 40.0, ..N }),
    ("Fun", "Underwater", Params { wobble: 0.03, echo: 0.3, highcut: 600.0, ..N }),
    ("Fun", "Space radio", Params { robot: 0.3, robot_hz: 120.0, lowcut: 300.0, highcut: 4000.0, noise: 0.01, reverb: 0.2, ..N }),
    ("Fun", "Baby", Params { pitch: 2.0, formant: 1.6, wobble: 0.02, ..N }),
    ("Fun", "Dizzy", Params { wobble: 0.1, chorus: 0.3, ..N }),
    ("Fun", "Nervous", Params { pitch: 1.15, formant: 1.05, wobble: 0.06, ..N }),
    ("Fun", "Sleepy", Params { pitch: 0.85, formant: 0.95, tone_hz: 3000.0, tone_db: -6.0, highcut: 4000.0, ..N }),
    ("Places", "Bathroom", Params { reverb: 0.5, room: 0.3, highcut: 9000.0, ..N }),
    ("Places", "Small room", Params { reverb: 0.3, room: 0.2, ..N }),
    ("Places", "Hall", Params { reverb: 0.5, room: 0.7, ..N }),
    ("Places", "Church", Params { reverb: 0.6, room: 0.95, ..N }),
    ("Places", "Stadium", Params { reverb: 0.5, room: 0.9, echo: 0.2, drive: 10.0, lowcut: 200.0, ..N }),
    ("Places", "Cave", Params { pitch: 0.9, formant: 0.9, echo: 0.5, reverb: 0.4, room: 0.8, highcut: 6000.0, ..N }),
    ("Places", "Canyon", Params { echo: 0.6, reverb: 0.2, room: 0.5, ..N }),
    ("Places", "Space station", Params { reverb: 0.4, room: 0.8, chorus: 0.3, robot: 0.1, robot_hz: 50.0, ..N }),
    ("Bad mic", "Cheap mic", Params { lowcut: 300.0, highcut: 4000.0, bits: 8.0, noise: 0.01, drive: 20.0, ..N }),
    ("Bad mic", "Potato mic", Params { lowcut: 400.0, highcut: 2500.0, hold: 8.0, bits: 4.0, noise: 0.02, drive: 50.0, ..N }),
    ("Bad mic", "Phone", Params { lowcut: 300.0, highcut: 3400.0, hold: 6.0, bits: 8.0, noise: 0.005, ..N }),
    ("Bad mic", "Walkie-talkie", Params { lowcut: 500.0, highcut: 2800.0, drive: 60.0, noise: 0.03, ..N }),
    ("Bad mic", "Laggy", Params { lowcut: 200.0, highcut: 5000.0, hold: 3.0, bits: 6.0, dropout: 0.5, ..N }),
    ("Bad mic", "Radio", Params { lowcut: 500.0, highcut: 3000.0, drive: 30.0, noise: 0.01, ..N }),
    ("Bad mic", "Megaphone", Params { lowcut: 600.0, highcut: 3500.0, drive: 80.0, echo: 0.1, ..N }),
    ("Bad mic", "Too loud", Params { drive: 100.0, bits: 6.0, lowcut: 150.0, ..N }),
];

impl Default for Params {
    fn default() -> Self { N }
}

/// RBJ biquad. Coefficients recomputed only when the settings change.
#[derive(Default)]
pub(crate) struct Biquad { key: (u8, f32, f32), b: [f32; 3], a: [f32; 2], x: [f32; 2], y: [f32; 2] }

pub(crate) const LOWPASS: u8 = 1;
const HIGHPASS: u8 = 2;
const BELL: u8 = 3;
const LOWSHELF: u8 = 4;
const HIGHSHELF: u8 = 5;

impl Biquad {
    pub(crate) fn run(&mut self, x: f32, kind: u8, f: f32, db: f32, sr: f32) -> f32 {
        if self.key != (kind, f, db) {
            self.key = (kind, f, db);
            let w = 2.0 * PI * f.min(sr * 0.45) / sr;
            let (c, s) = (w.cos(), w.sin());
            let (b, a0, a) = if kind == LOWSHELF || kind == HIGHSHELF {
                // RBJ shelf, slope 1. High shelf = low shelf with the cosine sign flipped.
                let (g, sg) = (10f32.powf(db / 40.0), if kind == HIGHSHELF { -1.0 } else { 1.0 });
                let (alpha, cc) = (s / 2.0 * 2f32.sqrt(), sg * c);
                let k = 2.0 * g.sqrt() * alpha;
                (
                    [g * ((g + 1.0) - (g - 1.0) * cc + k), sg * 2.0 * g * ((g - 1.0) - (g + 1.0) * cc), g * ((g + 1.0) - (g - 1.0) * cc - k)],
                    (g + 1.0) + (g - 1.0) * cc + k,
                    [sg * -2.0 * ((g - 1.0) + (g + 1.0) * cc), (g + 1.0) + (g - 1.0) * cc - k],
                )
            } else if kind == BELL {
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
    periods: [Option<f32>; 16], // newest pitch estimates, one per 10 ms; None = unvoiced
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
            periods: [None; 16],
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
        let len = self.dec.len();
        let minl = (self.sr / 2.0 / 500.0) as usize;
        for j in 0..len {
            let p = self.t - 2 * (len - j) as i64;
            self.dec[j] = 0.5 * (self.inb[p.rem_euclid(RING) as usize] + self.inb[(p + 1).rem_euclid(RING) as usize]);
        }
        yin(&self.dec, minl, &mut self.diff).map(|p| 2.0 * p)
    }

    fn process(&mut self, x: f32, ratio: f32, formant: f32) -> f32 {
        let (ratio, formant) = (ratio.clamp(0.25, 4.0), formant.clamp(0.5, MAX_FORMANT) as f64);
        self.inb[self.t.rem_euclid(RING) as usize] = x;
        self.t += 1;
        let hop = (self.sr / 100.0) as i64;
        if self.t % hop == 0 {
            self.periods[(self.t / hop) as usize % 16] = self.detect();
        }
        let o = self.t - 1 - self.delay; // time of the sample leaving now
        while self.next_syn <= (o as f64) + self.maxp as f64 + 1.0 {
            let c = self.next_syn;
            // The estimate whose analysis window was centred on this grain, not the newest one (~20 ms ahead).
            let heard = ((c + 1.25 * self.maxp as f64) / hop as f64).round() as usize;
            let period = self.periods[heard % 16];
            let tp = period.unwrap_or(hop as f32) as f64;
            // Unvoiced sounds (s, f, t, breath) have no pitch: repeating their grains would buzz.
            let ratio = if period.is_some() { ratio } else { 1.0 };
            if period.is_none() {
                self.amark = c;
            }
            let gain = 1.0 / ratio.max(1.0); // grains overlap `ratio` times when shifting up
            while self.amark + tp / 2.0 < c {
                // Next mark one period on, moved to where the wave best matches the last grain: peaks alone jitter, heard as roughness.
                let guess = (self.amark + tp) as i64;
                let r = (tp / 4.0) as i64;
                let (last, half) = (self.amark as i64, (tp / 2.0) as i64);
                let at = |i: i64| self.inb[i.rem_euclid(RING) as usize];
                let score = |m: i64| {
                    let (dot, energy) = (-half..half).step_by(4).fold((0.0, 1e-9f32), |(d, e), j| (d + at(last + j) * at(m + j), e + at(m + j).powi(2)));
                    dot / energy.sqrt()
                };
                self.amark = (guess - r..=guess + r).map(|m| (score(m), m)).max_by(|a, b| a.0.total_cmp(&b.0)).map_or(guess, |x| x.1) as f64;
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

/// YIN pitch period of `d` in samples, None when unvoiced or silent. `diff` sets the longest period.
pub(crate) fn yin(d: &[f32], minl: usize, diff: &mut [f32]) -> Option<f32> {
    let (len, maxl) = (d.len(), diff.len() - 1);
    if d.iter().map(|x| x * x).sum::<f32>() / (len as f32) < 1e-6 {
        return None;
    }
    let w = len - maxl;
    let mut run = 0.0;
    diff[0] = 1.0;
    for tau in 1..=maxl {
        let s: f32 = (0..w).map(|j| (d[j] - d[j + tau]).powi(2)).sum();
        run += s;
        diff[tau] = if run > 0.0 { s * tau as f32 / run } else { 1.0 };
    }
    // First dip near the deepest one: avoids locking onto formant ringing or octave errors.
    let best = diff[minl..maxl].iter().cloned().fold(f32::MAX, f32::min);
    if best > 0.35 {
        return None;
    }
    let mut tau = (minl..maxl).find(|&t| diff[t] < best + 0.03)?;
    while tau + 1 < maxl && diff[tau + 1] < diff[tau] {
        tau += 1;
    }
    let (a, b, c) = (diff[tau - 1], diff[tau], diff[tau + 1]);
    let den = a - 2.0 * b + c;
    let off = if den.abs() > 1e-9 { (0.5 * (a - c) / den).clamp(-1.0, 1.0) } else { 0.0 };
    Some(tau as f32 + off)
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

/// Mic clean-up settings (apply to every voice).
#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Mic {
    pub gain: f32,
    pub gate_db: f32,
    pub lowcut: f32,
    pub bass: f32,
    pub presence: f32,
    pub air: f32,
    pub comp: f32,
    pub denoise: f32, // DeepFilterNet3 noise cancel amount, 0 = off
    pub voice_only: bool, // with noise cancel: mute whenever nobody talks
}

impl Default for Mic {
    fn default() -> Self {
        Self { gain: 1.0, gate_db: -80.0, lowcut: 80.0, bass: 0.0, presence: 0.0, air: 0.0, comp: 0.3, denoise: 1.0, voice_only: true }
    }
}

pub const MIC_PRESETS: &[(&str, Mic)] = &[
    ("Natural", Mic { gain: 1.0, gate_db: -80.0, lowcut: 80.0, bass: 0.0, presence: 0.0, air: 0.0, comp: 0.3, denoise: 1.0, voice_only: true }),
    ("Broadcast", Mic { gain: 1.0, gate_db: -80.0, lowcut: 90.0, bass: 3.0, presence: 3.0, air: 2.0, comp: 0.7, denoise: 1.0, voice_only: true }),
    ("Bright", Mic { gain: 1.0, gate_db: -80.0, lowcut: 120.0, bass: -1.0, presence: 4.0, air: 5.0, comp: 0.4, denoise: 1.0, voice_only: true }),
    ("Warm", Mic { gain: 1.0, gate_db: -80.0, lowcut: 60.0, bass: 4.0, presence: 1.0, air: -2.0, comp: 0.4, denoise: 1.0, voice_only: true }),
    ("Cheap headset fix", Mic { gain: 1.0, gate_db: -80.0, lowcut: 150.0, bass: 5.0, presence: -2.0, air: 3.0, comp: 0.6, denoise: 1.0, voice_only: true }),
];

/// Gain -> noise cancel -> rumble cut -> noise gate -> 3-band EQ -> compressor.
pub struct MicChain {
    sr: f32,
    hp: Biquad,
    bass: Biquad,
    pres: Biquad,
    air: Biquad,
    gate: Gate,
    env: f32,
    ns: Box<DfTract>,
    ns_amount: f32,
    ns_in: ndarray::Array2<f32>,
    ns_len: usize,
    ns_out: VecDeque<f32>,
    vad: Option<crate::ai::Vad>, // None if it failed to load: everything passes
    open: f32,
    pub talking: bool, // the voice detector hears you
}

impl MicChain {
    pub fn new(sr: f32) -> Self {
        Self {
            sr,
            hp: Biquad::default(),
            bass: Biquad::default(),
            pres: Biquad::default(),
            air: Biquad::default(),
            gate: Gate::default(),
            env: 0.0,
            // Loaded here (about 0.1 s), not in the audio callback, so turning it on never glitches.
            ns: Box::new(DfTract::default()),
            ns_amount: -1.0,
            ns_in: ndarray::Array2::zeros((1, 480)),
            ns_len: 0,
            ns_out: VecDeque::new(),
            vad: crate::ai::Vad::new().ok(),
            open: 1.0,
            talking: false,
        }
    }

    /// DeepFilterNet3 (like Krisp, but open): 10 ms frames, 30 ms delay while on.
    // shortcut: the model is trained on 48 kHz; at 44.1 kHz it runs as-is and works a little worse. Resample if users report it.
    fn denoise(&mut self, x: f32, amount: f32) -> f32 {
        let hop = self.ns.hop_size;
        if amount != self.ns_amount {
            // Full strength removes everything that isn't voice; lower keeps some room sound (max cut in dB).
            self.ns.set_atten_lim(if amount >= 1.0 { 100.0 } else { amount * 40.0 });
            self.ns_amount = amount;
        }
        if self.ns_out.is_empty() {
            self.ns_out = std::iter::repeat_n(0.0, hop).collect();
        }
        self.ns_in[[0, self.ns_len]] = x;
        self.ns_len += 1;
        if self.ns_len == hop {
            let mut out = ndarray::Array2::<f32>::zeros((1, hop));
            if self.ns.process(self.ns_in.view(), out.view_mut()).is_err() {
                out.assign(&self.ns_in); // keep the voice if the model ever fails
            }
            self.ns_out.extend(out.iter());
            self.ns_len = 0;
        }
        self.ns_out.pop_front().unwrap_or(0.0)
    }

    pub fn process(&mut self, x: f32, m: &Mic) -> f32 {
        let sr = self.sr;
        let mut y = x * m.gain;
        self.talking = self.vad.as_mut().is_none_or(|v| v.run(y, sr));
        if m.denoise > 0.0 {
            // Loud key and mouse clicks can slip through the noise cancel. The detector hears the sound 30 ms
            // before it leaves the noise cancel, so the gate opens in time for the first letter.
            let (target, secs) = if self.talking || !m.voice_only { (1.0, 0.004) } else { (0.0, 0.03) };
            self.open += (target - self.open) / (secs * sr);
            if self.open < 1e-3 { self.open = 0.0; }
            y = self.denoise(y, m.denoise.min(1.0)) * self.open;
        } else if !self.ns_out.is_empty() {
            (self.ns_out, self.ns_len) = (VecDeque::new(), 0);
        }
        y = self.hp.run(y, HIGHPASS, m.lowcut.max(20.0), 0.0, sr);
        let threshold = if m.gate_db <= -80.0 { 0.0 } else { 10f32.powf(m.gate_db / 20.0) };
        y = self.gate.run(y, threshold, sr);
        if m.bass != 0.0 { y = self.bass.run(y, LOWSHELF, 150.0, m.bass, sr); }
        if m.presence != 0.0 { y = self.pres.run(y, BELL, 3500.0, m.presence, sr); }
        if m.air != 0.0 { y = self.air.run(y, HIGHSHELF, 10000.0, m.air, sr); }
        if m.comp > 0.0 {
            // Evens out loud and quiet words: fast attack, slow release, auto make-up gain.
            let a = if y.abs() > self.env { 1.0 / (0.005 * sr) } else { 1.0 / (0.12 * sr) };
            self.env += (y.abs() - self.env) * a;
            let level = 20.0 * (self.env + 1e-9).log10();
            let (thr, ratio) = (-10.0 - 20.0 * m.comp, 1.0 + 5.0 * m.comp);
            let reduce = (level - thr).max(0.0) * (1.0 - 1.0 / ratio);
            let makeup = -thr * (1.0 - 1.0 / ratio) * 0.5;
            y *= 10f32.powf((makeup - reduce) / 20.0);
        }
        y
    }
}

/// Soft limiter: untouched below 0.9, never above 1.0. Stops harsh clipping in Discord.
pub fn limit(y: f32) -> f32 {
    if y.abs() <= 0.9 { y } else { y.signum() * (0.9 + 0.1 * ((y.abs() - 0.9) / 0.1).tanh()) }
}

/// Effects that stack on top of any voice. Each sets only the fields that differ from N.
pub const ADDONS: &[(&str, Params)] = &[
    ("Echo", Params { echo: 0.45, ..N }),
    ("Big room", Params { reverb: 0.5, room: 0.8, ..N }),
    ("Bad mic", Params { lowcut: 300.0, highcut: 4000.0, bits: 8.0, noise: 0.01, drive: 20.0, ..N }),
    ("Radio", Params { lowcut: 500.0, highcut: 3000.0, drive: 30.0, noise: 0.01, ..N }),
    ("Laggy", Params { hold: 3.0, dropout: 0.4, ..N }),
    ("Robot", Params { robot: 0.6, ..N }),
    ("Chorus", Params { chorus: 0.6, ..N }),
];

fn fields(p: &Params) -> serde_json::Map<String, serde_json::Value> {
    match serde_json::to_value(p) {
        Ok(serde_json::Value::Object(m)) => m,
        _ => unreachable!("Params serializes to an object"),
    }
}

/// Is add-on `a` applied to `p`?
pub fn addon_on(p: &Params, a: &Params) -> bool {
    let (pm, am, n) = (fields(p), fields(a), fields(&N));
    am.iter().filter(|(k, v)| n[*k] != **v).all(|(k, v)| pm[k] == *v)
}

/// Turn add-on `a` on, or off by restoring its fields from `base` (the voice it was added to).
pub fn set_addon(p: &mut Params, a: &Params, on: bool, base: &Params) {
    let (mut pm, bm, n) = (fields(p), fields(base), fields(&N));
    for (k, v) in fields(a) {
        if n[&k] != v {
            pm.insert(k.clone(), if on { v } else { bm[&k].clone() });
        }
    }
    *p = serde_json::from_value(serde_json::Value::Object(pm)).unwrap_or(*p);
}

/// Mix two voices: `t` = 0 is all `a`, 1 is all `b`. Ratios and frequencies blend on a log scale,
/// so Woman (pitch 1.65) + Man (0.62) at 50% lands near your own voice, not above it.
pub fn blend(a: &Params, b: &Params, t: f32) -> Params {
    const LOG: &[&str] = &["pitch", "formant", "robot_hz", "tone_hz", "lowcut", "highcut", "hold"];
    let (am, bm) = (fields(a), fields(b));
    let t = t.clamp(0.0, 1.0) as f64;
    let mixed = am
        .iter()
        .map(|(k, av)| {
            let (x, y) = (av.as_f64().unwrap_or(0.0), bm[k].as_f64().unwrap_or(0.0));
            let v = if LOG.contains(&k.as_str()) && x > 0.0 && y > 0.0 { (x.ln() * (1.0 - t) + y.ln() * t).exp() } else { x * (1.0 - t) + y * t };
            (k.clone(), serde_json::json!(v))
        })
        .collect();
    serde_json::from_value(serde_json::Value::Object(mixed)).unwrap_or(*a)
}

/// Share code for a voice: paste it into another copy of the app.
pub fn to_code(name: &str, p: &Params) -> String {
    format!("VOICE1:{}", serde_json::to_string(&(name, p)).unwrap_or_default())
}

pub fn from_code(code: &str) -> Option<(String, Params)> {
    serde_json::from_str(code.trim().strip_prefix("VOICE1:")?).ok()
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
    dry: Vec<f32>,
    dw: usize,
    power: [f32; 3], // your voice now (20 ms), your voice lately, changed voice lately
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
            dry: vec![0.0; Psola::new(sr).delay as usize + 1], // dry copy delayed to line up with pitch shifter
            dw: 0,
            power: [0.0, 1e-7, 1e-7],
        }
    }

    /// Samples of delay the pitch shifter adds.
    pub fn latency(&self) -> usize {
        self.dry.len() - 1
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
        self.dry[self.dw] = x;
        self.dw = (self.dw + 1) % self.dry.len();
        let dry = self.dry[self.dw];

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

        // Every voice as loud as you are: drive and EQ made some 15 dB louder and others 7 dB quieter.
        // Learns only while you talk, so pauses and echo tails don't pump.
        let [now, before, after] = &mut self.power;
        *now += (dry * dry - *now) / (0.02 * self.sr);
        if *now > 1e-5 {
            *before += (dry * dry - *before) / (0.4 * self.sr);
            *after += (y * y - *after) / (0.4 * self.sr);
        }
        y *= (*before / *after).sqrt().clamp(0.05, 3.0);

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
        if p.mix < 1.0 { dry + (y - dry) * p.mix.max(0.0) } else { y }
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

    /// Similarity of `d` to itself `lag` samples later: 1 = periodic, 0 = noise.
    fn periodicity(d: &[f32], lag: usize) -> f32 {
        let n = d.len() - lag;
        (0..n).map(|i| d[i] * d[i + lag]).sum::<f32>() / (n as f32 * rms(&d[..n]) * rms(&d[lag..]))
    }

    fn hiss(n: usize) -> Vec<f32> {
        let mut fx = Effects::new(SR);
        (0..n).map(|_| (fx.rand() - 0.5) * 0.2).collect()
    }

    /// Repeating grains of an "s" turns it into a metallic buzz at the grain rate.
    #[test]
    fn hiss_stays_hiss_when_pitch_shifts() {
        let src = hiss(48000);
        let d = run(Params { pitch: 1.65, ..N }, |i| src[i]);
        let r = periodicity(&d, (SR / 100.0 / 1.65) as usize);
        println!("hiss periodicity {r:.2}");
        assert!(r.abs() < 0.1, "hiss buzzes: {r}");
        let level = rms(&d) / rms(&src);
        assert!((0.7..1.3).contains(&level), "hiss level {level}");
    }

    /// The pitch used must be the one at the grain, not the one heard ~20 ms later.
    #[test]
    fn vowel_stays_shifted_until_it_ends() {
        let (mut src, end) = (buzz(200.0, 0.97), 24000);
        src[end..].copy_from_slice(&hiss(48000 - end));
        let mut fx = Effects::new(SR);
        let out: Vec<f32> = src.iter().map(|&x| fx.process(x, &Params { pitch: 1.5, ..N })).collect();
        let stop = end + fx.latency() - 240; // last period blends into the hiss
        let r = periodicity(&out[stop - 960..stop], 160);
        println!("vowel end periodicity {r:.2}");
        assert!(r > 0.9, "end of the vowel lost its pitch: {r}");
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
    fn voices_are_equally_loud() {
        let mut src = buzz(120.0, 0.97);
        let k = 0.1 / rms(&src); // speech level: some voices add a fixed hiss
        src.iter_mut().for_each(|x| *x *= k);
        for (_, name, p) in PRESETS.iter().filter(|x| x.2.dropout == 0.0) {
            let db = 20.0 * (rms(&run(*p, |i| src[i])[12000..]) / rms(&src[24000..])).log10();
            assert!(db.abs() < 3.5, "{name} is {db:.1} dB off");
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
    fn strength_zero_is_clean_delayed_voice() {
        let p = Params { pitch: 1.8, drive: 50.0, mix: 0.0, ..N };
        let mut fx = Effects::new(SR);
        let src: Vec<f32> = (0..9600).map(|i| (i as f32 * 0.03).sin() * 0.5).collect();
        let out: Vec<f32> = src.iter().map(|&x| fx.process(x, &p)).collect();
        let d = Psola::new(SR).delay as usize;
        assert!((d..9600).all(|i| (out[i] - src[i - d]).abs() < 1e-6));
    }

    #[test]
    fn mic_eq_shelves_hit_their_gain() {
        let tone = |f: f32, m: Mic| {
            let mut c = MicChain::new(SR);
            let out: Vec<f32> = (0..24000).map(|i| c.process((2.0 * PI * f * i as f32 / SR).sin() * 0.1, &m)).collect();
            20.0 * (rms(&out[12000..]) / (0.1 / 2f32.sqrt())).log10()
        };
        let flat = Mic { comp: 0.0, lowcut: 20.0, denoise: 0.0, ..Mic::default() };
        assert!(tone(1000.0, flat).abs() < 0.5);
        assert!((tone(60.0, Mic { bass: 6.0, ..flat }) - 6.0).abs() < 1.0);
        assert!((tone(16000.0, Mic { air: 6.0, ..flat }) - 6.0).abs() < 1.0);
        assert!((tone(3500.0, Mic { presence: 6.0, ..flat }) - 6.0).abs() < 1.0);
        assert!(tone(30.0, Mic { lowcut: 120.0, ..flat }) < -15.0, "rumble not cut");
    }

    #[test]
    fn compressor_evens_out_loud_and_quiet() {
        let level = |amp: f32, comp: f32| {
            let mut c = MicChain::new(SR);
            let m = Mic { comp, denoise: 0.0, ..Mic::default() };
            let out: Vec<f32> = (0..24000).map(|i| c.process((i as f32 * 0.05).sin() * amp, &m)).collect();
            rms(&out[12000..])
        };
        let raw = level(0.5, 0.0) / level(0.05, 0.0);
        let squashed = level(0.5, 1.0) / level(0.05, 1.0);
        assert!(squashed < raw * 0.6, "compressor did nothing: {raw} vs {squashed}");
    }

    #[test]
    fn limiter_caps_peaks_and_leaves_normal_audio() {
        assert_eq!(limit(0.5), 0.5);
        assert!(limit(5.0) <= 1.0 && limit(-5.0) >= -1.0 && limit(0.95) > 0.9);
    }

    #[test]
    fn noise_cancel_removes_noise_keeps_voice() {
        let mut chain = MicChain::new(48000.0);
        let m = Mic { comp: 0.0, voice_only: false, ..Mic::default() }; // the buzz below is no real voice
        let mut seed = 1u32;
        let rms = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
        // 1 s of hiss and keyboard-like clicks, then 1 s of the same with a buzzy 150 Hz "voice" on top (30 ms late out)
        // syllables at 2 per second: a steady tone counts as noise to the model, like it should
        let voice = |i: usize| {
            let t = i as f32 / 48000.0;
            (1..20).map(|h| (t * 150.0 * h as f32 * std::f32::consts::TAU).sin() / h as f32).sum::<f32>() * 0.1 * (t * 4.0 * std::f32::consts::PI).sin().max(0.0)
        };
        let (mut noise, mut out) = (vec![], vec![]);
        for i in 0..96000 {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let r = seed as f32 / u32::MAX as f32 - 0.5;
            let n = r * 0.06 + if i % 7000 < 200 { r * 0.8 } else { 0.0 };
            noise.push(n);
            out.push(chain.process(n + if i >= 48000 { voice(i) } else { 0.0 }, &m));
        }
        let drop = 20.0 * (rms(&out[24000..48000]) / rms(&noise[24000..48000])).log10();
        assert!(drop < -20.0, "noise only dropped {drop:.1} dB");
        let kept = 20.0 * (rms(&out[72000..96000]) / rms(&(70560..94560).map(voice).collect::<Vec<_>>())).log10();
        assert!(kept > -6.0, "voice dropped {kept:.1} dB");
    }

    #[test]
    fn blend_mixes_two_voices() {
        let voice = |n: &str| PRESETS.iter().find(|x| x.1 == n).unwrap().2;
        let (woman, man, robot) = (voice("Woman"), voice("Man"), voice("Robot"));
        assert_eq!(blend(&woman, &man, 0.0), woman);
        let full = blend(&woman, &man, 1.0);
        assert!((full.pitch - man.pitch).abs() < 1e-4 && (full.formant - man.formant).abs() < 1e-4);
        let half = blend(&woman, &man, 0.5);
        assert!((half.pitch - (woman.pitch * man.pitch).sqrt()).abs() < 1e-3, "log blend, got {}", half.pitch);
        let r = blend(&woman, &robot, 0.5);
        assert!((r.robot - 0.5).abs() < 1e-4 && r.pitch > 1.2, "half robot keeps some woman pitch");
    }

    #[test]
    fn addons_stack_and_come_off_cleanly() {
        let woman = PRESETS.iter().find(|x| x.1 == "Woman").unwrap().2;
        let (echo, bad) = (&ADDONS[0].1, &ADDONS[2].1);
        let mut p = woman;
        set_addon(&mut p, echo, true, &woman);
        set_addon(&mut p, bad, true, &woman);
        assert!(addon_on(&p, echo) && addon_on(&p, bad));
        assert_eq!((p.pitch, p.formant, p.echo, p.bits), (woman.pitch, woman.formant, 0.45, 8.0));
        set_addon(&mut p, echo, false, &woman);
        set_addon(&mut p, bad, false, &woman);
        assert_eq!(p, woman);
        assert!(!addon_on(&woman, echo));
    }

    #[test]
    fn share_code_round_trips() {
        let p = PRESETS[3].2;
        assert_eq!(from_code(&to_code("My \"cool\" voice", &p)), Some(("My \"cool\" voice".into(), p)));
        assert_eq!(from_code("garbage"), None);
    }

    #[test]
    fn every_preset_is_in_a_group_and_named_uniquely() {
        let mut names: Vec<&str> = PRESETS.iter().map(|x| x.1).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), PRESETS.len(), "duplicate preset name");
        assert!(PRESETS.iter().all(|x| GROUPS.contains(&x.0)), "preset with unknown group");
        assert!(PRESETS.len() >= 110);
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
