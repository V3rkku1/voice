// Updater over GitHub Releases using Windows' built-in curl.exe. Skipped: HTTP/TLS crates, signature checks.
use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

pub const REPO: &str = "v3rkku1/voice";
pub static RESTART: AtomicBool = AtomicBool::new(false);

#[derive(Clone)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub dml: Option<String>, // DirectML.dll for AI voices on the GPU
}

fn curl() -> Command {
    let mut c = crate::system::hidden("curl");
    c.args(["-fsSL", "-A", "voice-updater"]);
    c
}

pub fn newer(a: &str, b: &str) -> bool {
    let v = |s: &str| s.split('.').map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    v(a) > v(b)
}

/// Some(release) when GitHub has a newer version with an .exe attached.
/// Picks the highest version of all releases, not GitHub's "latest" flag, which follows publish order.
pub fn check() -> Result<Option<Release>, String> {
    let out = curl()
        .arg(format!("https://api.github.com/repos/{REPO}/releases?per_page=30"))
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("couldn't reach GitHub".into());
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    Ok(best(&v, env!("CARGO_PKG_VERSION")))
}

fn best(releases: &serde_json::Value, current: &str) -> Option<Release> {
    let mut top: Option<Release> = None;
    for v in releases.as_array().into_iter().flatten() {
        if v["draft"] == true || v["prerelease"] == true {
            continue;
        }
        let tag = v["tag_name"].as_str().unwrap_or("").trim_start_matches('v');
        let asset = |name: &str| {
            v["assets"].as_array().into_iter().flatten().find(|a| a["name"] == name).and_then(|a| a["browser_download_url"].as_str()).map(String::from)
        };
        // voice.exe, not the installer; a release still being built has none yet
        if let Some(url) = asset("voice.exe") {
            if newer(tag, top.as_ref().map_or(current, |r| r.version.as_str())) {
                top = Some(Release { version: tag.into(), url, dml: asset("DirectML.dll") });
            }
        }
    }
    top
}

/// Downloads the new exe and swaps it in. Caller closes the app; main() then relaunches.
pub fn install(r: &Release) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let (new, old) = (exe.with_extension("new"), exe.with_extension("old"));
    let ok = curl().arg("-o").arg(&new).arg(&r.url).status().map_err(|e| e.to_string())?.success();
    if !ok || !fs::read(&new).is_ok_and(|b| b.starts_with(b"MZ")) {
        let _ = fs::remove_file(&new);
        return Err("download failed".into());
    }
    // Windows lets a running exe be renamed but not overwritten.
    let _ = fs::remove_file(&old);
    fs::rename(&exe, &old).map_err(|e| e.to_string())?;
    if let Err(e) = fs::rename(&new, &exe) {
        let _ = fs::rename(&old, &exe);
        return Err(e.to_string());
    }
    // Installs from before AI voices lack DirectML.dll; without it AI voices run on the CPU.
    let dll = exe.with_file_name("DirectML.dll");
    if let (false, Some(u)) = (dll.exists(), &r.dml) {
        let part = dll.with_extension("part");
        if curl().arg("-o").arg(&part).arg(u).status().is_ok_and(|s| s.success()) {
            let _ = fs::rename(&part, &dll);
        }
    }
    RESTART.store(true, Ordering::SeqCst);
    Ok(())
}

pub fn relaunch_if_updated() {
    if RESTART.load(Ordering::SeqCst) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).spawn();
        }
    }
}

pub fn cleanup_old() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = fs::remove_file(exe.with_extension("old"));
    }
}

#[test]
fn picks_highest_release_with_exe() {
    let exe = |t: &str| serde_json::json!({"tag_name": t, "assets": [{"name": "voice.exe", "browser_download_url": format!("u{t}")}]});
    let v = serde_json::json!([exe("v0.8.2"), exe("v0.9.0"), {"tag_name": "v1.0.0", "assets": []}, {"tag_name": "v2.0.0", "prerelease": true, "assets": [{"name": "voice.exe"}]}, exe("v0.8.10")]);
    assert_eq!(best(&v, "0.8.3").unwrap().url, "uv0.9.0");
    assert!(best(&v, "0.9.0").is_none());
}

#[test]
fn version_compare() {
    assert!(newer("0.2.0", "0.1.9"));
    assert!(newer("1.0.0", "0.10.0"));
    assert!(newer("0.1.10", "0.1.9"));
    assert!(!newer("0.1.0", "0.1.0"));
    assert!(!newer("", "0.1.0"));
}
