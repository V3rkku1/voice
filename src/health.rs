// Spots common setup problems from live audio stats and device choices.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fix {
    Restart,
    AutoTune,
    LowerGain,
    OpenPrivacy,
    EnableMonitor,
    InstallCable,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Problem {
    pub warn: bool, // false = tip
    pub text: String,
    pub fix: Option<Fix>,
}

#[derive(Default)]
pub struct Facts {
    pub live: bool,
    pub secs_live: f32,
    pub stalled: bool,
    pub recent_db: f32, // loudest recent level after mic clean-up
    pub floor_db: f32,  // background noise level after mic clean-up
    pub clips: f32,
    pub gate_on: bool,
    pub error: String,
    pub output: String,
    pub monitor: Option<String>,
    pub cable_installed: bool,
}

/// VB-Cable's playback side. Newer Windows names it "Speakers (VB-Audio Virtual Cable)", not "CABLE Input".
pub fn is_cable(name: &str) -> bool {
    name.contains("CABLE Input") || name.contains("VB-Audio Virtual Cable") && !name.contains("CABLE Output")
}

fn speakers(name: &str) -> bool {
    let n = name.to_lowercase();
    n.contains("speaker") && !n.contains("headphone") && !n.contains("headset") && !is_cable(name)
}

pub fn diagnose(f: &Facts) -> Vec<Problem> {
    let mut v = vec![];
    let mut add = |warn: bool, text: &str, fix: Option<Fix>| v.push(Problem { warn, text: text.into(), fix });
    let to_cable = is_cable(&f.output);
    if f.error.contains("-2147024891") { // E_ACCESSDENIED: mic privacy (message text is localized)
        add(true, "Windows is blocking the mic. Turn on \"Let desktop apps access your microphone\", then press Start.", Some(Fix::OpenPrivacy));
    } else if !f.error.is_empty() {
        add(true, &format!("Audio error: {}", f.error), Some(Fix::Restart));
    }
    if f.live && f.stalled {
        add(true, "Audio stopped. The device may be unplugged or used by another app.", Some(Fix::Restart));
    } else if f.live && f.secs_live > 3.0 && f.recent_db < -70.0 {
        add(true, "Your mic is silent. Check its mute switch, Windows microphone privacy, or pick another mic in Setup.", Some(Fix::OpenPrivacy));
    }
    if f.live && f.clips > 5.0 {
        add(true, "Your mic is too loud and distorting. Lower Mic boost (or the mic volume in Windows).", Some(Fix::LowerGain));
    }
    if f.live && f.secs_live > 5.0 && f.recent_db >= -70.0 && f.recent_db < -38.0 {
        add(false, "Your voice is quiet. Auto-tune can set the right level.", Some(Fix::AutoTune));
    }
    if f.live && f.secs_live > 3.0 && f.floor_db > -50.0 && !f.gate_on {
        add(false, "Background noise detected. Auto-tune turns on the noise gate for you.", Some(Fix::AutoTune));
    }
    if !to_cable && speakers(&f.output) || f.monitor.as_deref().is_some_and(speakers) {
        add(false, "Your voice plays on what looks like speakers. If so, the mic will echo it: use headphones.", None);
    }
    if to_cable && f.monitor.is_none() {
        add(false, "You can't hear yourself right now. Turn on \"Hear yourself\" to check your voice.", Some(Fix::EnableMonitor));
    }
    if !f.cable_installed {
        add(false, "To use your voice in Discord or games, install the virtual cable.", Some(Fix::InstallCable));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn healthy() -> Facts {
        Facts {
            live: true,
            secs_live: 10.0,
            recent_db: -20.0,
            floor_db: -70.0,
            output: "CABLE Input (VB-Audio Virtual Cable)".into(),
            monitor: Some("Headphones (USB)".into()),
            cable_installed: true,
            ..Default::default()
        }
    }

    fn fixes(f: &Facts) -> Vec<Option<Fix>> {
        diagnose(f).into_iter().map(|p| p.fix).collect()
    }

    #[test]
    fn healthy_setup_has_no_problems() {
        assert_eq!(diagnose(&healthy()), vec![]);
    }

    #[test]
    fn detects_each_problem() {
        assert_eq!(fixes(&Facts { recent_db: -90.0, ..healthy() }), vec![Some(Fix::OpenPrivacy)]);
        assert_eq!(fixes(&Facts { stalled: true, ..healthy() }), vec![Some(Fix::Restart)]);
        assert_eq!(fixes(&Facts { clips: 20.0, ..healthy() }), vec![Some(Fix::LowerGain)]);
        assert_eq!(fixes(&Facts { recent_db: -50.0, ..healthy() }), vec![Some(Fix::AutoTune)]);
        assert_eq!(fixes(&Facts { floor_db: -40.0, ..healthy() }), vec![Some(Fix::AutoTune)]);
        assert!(fixes(&Facts { floor_db: -40.0, gate_on: true, ..healthy() }).is_empty());
        assert_eq!(fixes(&Facts { monitor: None, ..healthy() }), vec![Some(Fix::EnableMonitor)]);
        let blocked = "Failed to initialize audio client: Access is denied. (os error -2147024891)";
        assert_eq!(fixes(&Facts { error: blocked.into(), ..healthy() }), vec![Some(Fix::OpenPrivacy)]);
        assert!(diagnose(&Facts { output: "Speakers (VB-Audio Virtual Cable)".into(), ..healthy() }).is_empty());
        assert_eq!(fixes(&Facts { output: "Speakers (Realtek)".into(), monitor: None, cable_installed: false, ..healthy() }), vec![None, Some(Fix::InstallCable)]);
    }

    #[test]
    fn silent_mic_only_flagged_after_warmup() {
        assert!(diagnose(&Facts { recent_db: -90.0, secs_live: 1.0, ..healthy() }).is_empty());
    }
}
