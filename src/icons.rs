// Hand-drawn line icons on a 24x24 grid, painted with egui shapes (no icon font or SVG crate).
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, vec2};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Icon {
    Logo,
    Mic,
    MicOff,
    Sliders,
    Headphones,
    Gear,
    Play,
    Stop,
    Record,
    Bookmark,
    Shuffle,
    Star,
    Download,
    Refresh,
    Check,
    Warning,
    Info,
    Sparkle,
    Lock,
    Speaker,
    Folder,
    Upload,
    Plus,
    // voice groups
    Person,
    Face,
    Gamepad,
    Film,
    Horns,
    Planet,
    Bolt,
    Gift,
    Home,
    Cassette,
}

/// Icon for a voice group name from dsp::GROUPS.
pub fn for_group(g: &str) -> Icon {
    match g {
        "Realistic" => Icon::Person,
        "Characters" => Icon::Face,
        "Anime" => Icon::Sparkle,
        "Gaming" => Icon::Gamepad,
        "Movie & TV" => Icon::Film,
        "Creatures" => Icon::Horns,
        "Sci-fi" => Icon::Planet,
        "Fun" => Icon::Bolt,
        "Holiday" => Icon::Gift,
        "Places" => Icon::Home,
        "Retro" => Icon::Cassette,
        "Bad mic" => Icon::MicOff,
        _ => Icon::Star,
    }
}

struct Pen<'a> {
    p: &'a Painter,
    r: Rect,
    s: f32,
    c: Color32,
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.r.min + vec2(x * self.s, y * self.s)
    }
    fn stroke(&self) -> Stroke {
        Stroke::new((1.8 * self.s).max(1.2), self.c)
    }
    fn line(&self, pts: &[(f32, f32)]) {
        let v = pts.iter().map(|&(x, y)| self.at(x, y)).collect();
        self.p.add(Shape::line(v, self.stroke()));
    }
    fn closed(&self, pts: &[(f32, f32)]) {
        let v = pts.iter().map(|&(x, y)| self.at(x, y)).collect();
        self.p.add(Shape::closed_line(v, self.stroke()));
    }
    /// Filled convex polygon.
    fn fill(&self, pts: &[(f32, f32)]) {
        let v = pts.iter().map(|&(x, y)| self.at(x, y)).collect();
        self.p.add(Shape::convex_polygon(v, self.c, Stroke::NONE));
    }
    fn circle(&self, x: f32, y: f32, r: f32) {
        self.p.circle_stroke(self.at(x, y), r * self.s, self.stroke());
    }
    fn dot(&self, x: f32, y: f32, r: f32) {
        self.p.circle_filled(self.at(x, y), r * self.s, self.c);
    }
    /// Arc from angle a0 to a1 (radians, 0 = right, clockwise on screen).
    fn arc(&self, x: f32, y: f32, r: f32, a0: f32, a1: f32) {
        let n = 24;
        let v = (0..=n).map(|i| a0 + (a1 - a0) * i as f32 / n as f32).map(|a| self.at(x + r * a.cos(), y + r * a.sin())).collect();
        self.p.add(Shape::line(v, self.stroke()));
    }
    fn rrect(&self, x: f32, y: f32, w: f32, h: f32, rad: f32) {
        let r = Rect::from_min_size(self.at(x, y), vec2(w * self.s, h * self.s));
        self.p.rect_stroke(r, rad * self.s, self.stroke(), eframe::egui::StrokeKind::Middle);
    }
    fn rfill(&self, x: f32, y: f32, w: f32, h: f32, rad: f32) {
        let r = Rect::from_min_size(self.at(x, y), vec2(w * self.s, h * self.s));
        self.p.rect_filled(r, rad * self.s, self.c);
    }
}

fn mic(d: &Pen) {
    d.rrect(9.0, 2.5, 6.0, 12.0, 3.0);
    d.arc(12.0, 10.5, 6.5, 0.0, PI);
    d.line(&[(12.0, 17.0), (12.0, 21.0)]);
    d.line(&[(8.5, 21.0), (15.5, 21.0)]);
}

pub fn paint(p: &Painter, rect: Rect, icon: Icon, c: Color32) {
    let s = rect.width().min(rect.height()) / 24.0;
    let r = Rect::from_center_size(rect.center(), vec2(24.0 * s, 24.0 * s));
    let d = Pen { p, r, s, c };
    match icon {
        Icon::Logo => {
            for (x, h) in [(4.0, 4.0), (8.0, 10.0), (12.0, 16.0), (16.0, 10.0), (20.0, 4.0)] {
                d.line(&[(x, 12.0 - h / 2.0), (x, 12.0 + h / 2.0)]);
            }
        }
        Icon::Mic => mic(&d),
        Icon::MicOff => {
            mic(&d);
            d.line(&[(3.0, 3.0), (21.0, 21.0)]);
        }
        Icon::Sliders => {
            for (y, k) in [(6.0, 9.0), (12.0, 15.0), (18.0, 7.0)] {
                d.line(&[(3.0, y), (21.0, y)]);
                d.dot(k, y, 2.6);
            }
        }
        Icon::Headphones => {
            d.arc(12.0, 13.0, 8.5, PI, TAU);
            d.rrect(3.5, 13.0, 4.0, 7.0, 1.5);
            d.rrect(16.5, 13.0, 4.0, 7.0, 1.5);
        }
        Icon::Gear => {
            d.circle(12.0, 12.0, 3.0);
            d.circle(12.0, 12.0, 7.0);
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                d.line(&[(12.0 + 7.0 * a.cos(), 12.0 + 7.0 * a.sin()), (12.0 + 10.0 * a.cos(), 12.0 + 10.0 * a.sin())]);
            }
        }
        Icon::Play => d.fill(&[(7.0, 4.5), (19.5, 12.0), (7.0, 19.5)]),
        Icon::Stop => d.rfill(6.0, 6.0, 12.0, 12.0, 2.5),
        Icon::Record => d.dot(12.0, 12.0, 7.0),
        Icon::Bookmark => d.closed(&[(6.0, 3.0), (18.0, 3.0), (18.0, 21.0), (12.0, 16.5), (6.0, 21.0)]),
        Icon::Shuffle => {
            d.line(&[(3.0, 7.0), (7.5, 7.0), (16.5, 17.0), (21.0, 17.0)]);
            d.line(&[(3.0, 17.0), (7.5, 17.0), (16.5, 7.0), (21.0, 7.0)]);
            d.line(&[(18.0, 4.0), (21.0, 7.0), (18.0, 10.0)]);
            d.line(&[(18.0, 14.0), (21.0, 17.0), (18.0, 20.0)]);
        }
        Icon::Star => {
            let pts: Vec<(f32, f32)> = (0..10)
                .map(|i| {
                    let a = -FRAC_PI_2 + i as f32 * PI / 5.0;
                    let r = if i % 2 == 0 { 9.5 } else { 4.2 };
                    (12.0 + r * a.cos(), 12.5 + r * a.sin())
                })
                .collect();
            d.closed(&pts);
        }
        Icon::Download => {
            d.line(&[(12.0, 3.0), (12.0, 15.0)]);
            d.line(&[(7.0, 10.0), (12.0, 15.0), (17.0, 10.0)]);
            d.line(&[(4.0, 20.0), (20.0, 20.0)]);
        }
        Icon::Upload => {
            d.line(&[(12.0, 15.0), (12.0, 3.0)]);
            d.line(&[(7.0, 8.0), (12.0, 3.0), (17.0, 8.0)]);
            d.line(&[(4.0, 20.0), (20.0, 20.0)]);
        }
        Icon::Refresh => {
            d.arc(12.0, 12.0, 8.5, 0.0, 1.75 * PI);
            d.line(&[(18.0, 6.0), (20.5, 8.0)]);
            d.line(&[(20.5, 3.5), (20.5, 8.0), (16.0, 8.0)]);
        }
        Icon::Plus => {
            d.line(&[(12.0, 5.0), (12.0, 19.0)]);
            d.line(&[(5.0, 12.0), (19.0, 12.0)]);
        }
        Icon::Check => d.line(&[(4.5, 12.5), (9.5, 17.5), (19.5, 6.5)]),
        Icon::Warning => {
            d.closed(&[(12.0, 3.0), (22.0, 20.5), (2.0, 20.5)]);
            d.line(&[(12.0, 9.5), (12.0, 14.0)]);
            d.dot(12.0, 17.2, 1.2);
        }
        Icon::Info => {
            d.circle(12.0, 12.0, 9.5);
            d.line(&[(12.0, 11.0), (12.0, 16.5)]);
            d.dot(12.0, 7.8, 1.2);
        }
        Icon::Sparkle => {
            d.closed(&[(12.0, 2.0), (14.2, 9.8), (22.0, 12.0), (14.2, 14.2), (12.0, 22.0), (9.8, 14.2), (2.0, 12.0), (9.8, 9.8)]);
        }
        Icon::Lock => {
            d.rrect(5.0, 11.0, 14.0, 10.0, 2.0);
            d.arc(12.0, 8.0, 4.0, PI, TAU);
            d.line(&[(8.0, 8.0), (8.0, 11.0)]);
            d.line(&[(16.0, 8.0), (16.0, 11.0)]);
        }
        Icon::Speaker => {
            d.closed(&[(3.5, 9.0), (7.5, 9.0), (12.5, 4.5), (12.5, 19.5), (7.5, 15.0), (3.5, 15.0)]);
            d.arc(13.0, 12.0, 4.0, -0.8, 0.8);
            d.arc(13.0, 12.0, 7.5, -0.8, 0.8);
        }
        Icon::Folder => d.closed(&[(3.0, 5.5), (9.5, 5.5), (11.5, 8.0), (21.0, 8.0), (21.0, 19.0), (3.0, 19.0)]),
        Icon::Person => {
            d.circle(12.0, 7.5, 4.0);
            d.arc(12.0, 21.5, 8.0, PI, TAU);
        }
        Icon::Face => {
            d.circle(12.0, 12.0, 9.5);
            d.arc(12.0, 12.0, 5.0, 0.45, PI - 0.45);
            d.dot(8.8, 9.5, 1.3);
            d.dot(15.2, 9.5, 1.3);
        }
        Icon::Gamepad => {
            d.rrect(2.0, 6.5, 20.0, 11.5, 5.5);
            d.line(&[(7.0, 10.0), (7.0, 14.5)]);
            d.line(&[(4.8, 12.25), (9.2, 12.25)]);
            d.dot(15.5, 10.8, 1.3);
            d.dot(18.0, 13.6, 1.3);
        }
        Icon::Film => {
            d.rrect(3.0, 4.0, 18.0, 16.0, 2.0);
            d.line(&[(3.0, 9.0), (21.0, 9.0)]);
            d.line(&[(7.5, 4.0), (10.0, 9.0)]);
            d.line(&[(13.0, 4.0), (15.5, 9.0)]);
        }
        Icon::Horns => {
            d.circle(12.0, 13.5, 7.5);
            d.line(&[(6.5, 8.5), (4.0, 2.5), (9.5, 6.6)]);
            d.line(&[(17.5, 8.5), (20.0, 2.5), (14.5, 6.6)]);
            d.dot(9.3, 13.0, 1.3);
            d.dot(14.7, 13.0, 1.3);
        }
        Icon::Planet => {
            d.circle(12.0, 12.0, 5.5);
            let (ca, sa) = ((-0.35f32).cos(), (-0.35f32).sin());
            let pts: Vec<(f32, f32)> = (0..=40)
                .map(|i| {
                    let t = i as f32 * TAU / 40.0;
                    let (x, y) = (10.5 * t.cos(), 3.2 * t.sin());
                    (12.0 + x * ca - y * sa, 12.0 + x * sa + y * ca)
                })
                .collect();
            d.line(&pts);
        }
        Icon::Bolt => d.closed(&[(13.5, 2.0), (4.5, 13.5), (11.5, 13.5), (10.5, 22.0), (19.5, 10.0), (12.5, 10.0)]),
        Icon::Gift => {
            d.rrect(3.0, 8.5, 18.0, 4.5, 1.0);
            d.rrect(5.0, 13.0, 14.0, 8.0, 1.0);
            d.line(&[(12.0, 8.5), (12.0, 21.0)]);
            d.closed(&[(12.0, 8.5), (8.0, 4.0), (6.5, 6.5), (8.0, 8.5)]);
            d.closed(&[(12.0, 8.5), (16.0, 4.0), (17.5, 6.5), (16.0, 8.5)]);
        }
        Icon::Home => {
            d.line(&[(2.5, 11.5), (12.0, 3.0), (21.5, 11.5)]);
            d.line(&[(5.0, 9.5), (5.0, 21.0), (19.0, 21.0), (19.0, 9.5)]);
            d.rrect(10.0, 14.5, 4.0, 6.5, 1.0);
        }
        Icon::Cassette => {
            d.rrect(2.0, 5.0, 20.0, 14.0, 2.0);
            d.circle(8.0, 11.0, 2.0);
            d.circle(16.0, 11.0, 2.0);
            d.line(&[(10.0, 11.0), (14.0, 11.0)]);
            d.line(&[(6.0, 19.0), (7.5, 15.5), (16.5, 15.5), (18.0, 19.0)]);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_group_has_its_own_icon() {
        let icons: Vec<_> = crate::dsp::GROUPS.iter().map(|g| super::for_group(g)).collect();
        assert!(!icons.contains(&super::Icon::Star), "a group fell through to the default icon");
        for (i, a) in icons.iter().enumerate() {
            assert!(!icons[i + 1..].contains(a), "{a:?} used twice");
        }
    }
}
