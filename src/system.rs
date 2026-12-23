// Windows helpers, mostly via built-in tools (PowerShell, reg, curl). Skipped: winreg.
use std::process::Command;

/// Command with no console window flashing up.
pub fn hidden(program: &str) -> Command {
    #[allow(unused_mut)] // mut needed on Windows only
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

// VB-Cable may not be redistributed, so download it from VB-Audio on the user's PC,
// refuse it unless Windows says the installer's signature is valid, then run it silently as admin.
const INSTALL_CABLE: &str = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = 'Tls12'
$dir = Join-Path $env:TEMP 'voice-vbcable'
Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory $dir | Out-Null
$page = (Invoke-WebRequest 'https://vb-audio.com/Cable/' -UseBasicParsing).Content
$links = [regex]::Matches($page, 'https://download\.vb-audio\.com/Download_CABLE/VBCABLE_Driver_Pack(\d+)\.zip')
$url = ($links | Sort-Object { [int]$_.Groups[1].Value } | Select-Object -Last 1).Value
if (-not $url) { $url = 'https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip' }
Invoke-WebRequest $url -OutFile "$dir\cable.zip" -UseBasicParsing
Expand-Archive "$dir\cable.zip" $dir
$setup = Join-Path $dir $(if ([Environment]::Is64BitOperatingSystem) { 'VBCABLE_Setup_x64.exe' } else { 'VBCABLE_Setup.exe' })
$sig = Get-AuthenticodeSignature $setup
if ($sig.Status -ne 'Valid') { throw "VB-Cable installer signature check failed: $($sig.Status)" }
Start-Process $setup -ArgumentList '-i', '-h' -Verb RunAs -Wait
"#;

/// Blocks until the VB-Cable setup finishes. The user sees one Windows admin prompt.
pub fn install_cable() -> Result<(), String> {
    let script = std::env::temp_dir().join("voice-install-cable.ps1");
    std::fs::write(&script, INSTALL_CABLE).map_err(|e| e.to_string())?;
    let out = hidden("powershell")
        .env_remove("PSModulePath") // PowerShell 7's modules break Windows PowerShell's Expand-Archive when inherited
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .output()
        .map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&script);
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(if err.contains("canceled by the user") {
        "Install cancelled at the Windows prompt.".into()
    } else {
        err.lines().find(|l| !l.trim().is_empty()).unwrap_or("install failed").trim().to_string()
    })
}

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

pub fn startup_enabled() -> bool {
    hidden("reg").args(["query", RUN_KEY, "/v", "VoiceChanger"]).output().is_ok_and(|o| o.status.success())
}

pub fn set_startup(on: bool) {
    let _ = if on {
        let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
        hidden("reg").args(["add", RUN_KEY, "/v", "VoiceChanger", "/t", "REG_SZ", "/d", &format!("\"{exe}\""), "/f"]).output()
    } else {
        hidden("reg").args(["delete", RUN_KEY, "/v", "VoiceChanger", "/f"]).output()
    };
}

/// Endpoint IDs of the real default mic while the cable stands in for it. On disk so a crash can't lose them.
fn mic_file() -> std::path::PathBuf {
    crate::ai::dir().with_file_name("real-mic.txt")
}

/// Windows' default mic (or speakers) as an endpoint ID, for a role: 0 = normal, 2 = calls.
pub fn default_device(mic: bool, role: i32) -> Option<String> {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::{Media::Audio::*, System::Com::*};
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED); // an error means COM already runs on this thread: fine
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let id = all.GetDefaultAudioEndpoint(if mic { eCapture } else { eRender }, ERole(role)).ok()?.GetId().ok()?;
        let s = id.to_string().ok();
        CoTaskMemFree(Some(id.0 as _));
        s
    }
    #[cfg(not(windows))]
    {
        let _ = (mic, role);
        None
    }
}

/// Makes an endpoint the Windows default for a role. Undocumented but unchanged since Windows 7:
/// the Sound control panel and every audio switcher use this same interface. No admin needed.
pub fn set_default_device(id: &str, role: i32) -> Result<(), String> {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Com::*;
        use windows::core::{GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR};
        const CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
        const POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
        const SET_DEFAULT_ENDPOINT: usize = 13; // place in the method table: 3 of IUnknown, then 10 others
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let client: IUnknown = CoCreateInstance(&CLIENT, None, CLSCTX_ALL).map_err(|e| e.message())?;
        let mut raw = std::ptr::null_mut();
        client.query(&POLICY_CONFIG, &mut raw).ok().map_err(|e| e.message())?;
        let config = IUnknown::from_raw(raw); // releases it when done
        let table = *(config.as_raw() as *const *const usize);
        let set: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, i32) -> HRESULT = std::mem::transmute(*table.add(SET_DEFAULT_ENDPOINT));
        let id = HSTRING::from(id);
        set(config.as_raw(), PCWSTR(id.as_ptr()), role).ok().map_err(|e| e.message())
    }
    #[cfg(not(windows))]
    {
        let _ = (id, role);
        Err("Windows only".into())
    }
}

/// While this lives, the given mic is the Windows default, so apps set to "Default" use it. Dropping it puts the real mic back.
pub struct DefaultMic;

impl DefaultMic {
    pub fn take(id: &str) -> Result<Self, String> {
        let old = [0, 2].map(|role| default_device(true, role).unwrap_or_default());
        if old.iter().any(|o| o != id) {
            let _ = std::fs::create_dir_all(crate::ai::dir());
            std::fs::write(mic_file(), format!("{id}\n{}\n{}", old[0], old[1])).map_err(|e| e.to_string())?;
        }
        let guard = Self; // from here on a failure also restores
        for role in 0..3 {
            set_default_device(id, role)?;
        }
        Ok(guard)
    }
}

impl Drop for DefaultMic {
    fn drop(&mut self) {
        restore_mic();
    }
}

/// Puts the real default mic back, also after a crash. A default you picked yourself meanwhile is left alone.
pub fn restore_mic() {
    let Ok(text) = std::fs::read_to_string(mic_file()) else { return };
    let ids: Vec<&str> = text.lines().collect();
    if let [cable, normal, calls] = ids[..] {
        for (role, old) in [(0, normal), (1, normal), (2, calls)] {
            if !old.is_empty() && default_device(true, role).as_deref() == Some(cable) {
                let _ = set_default_device(old, role);
            }
        }
    }
    let _ = std::fs::remove_file(mic_file());
}

/// Open a folder, web page or Windows Settings page (e.g. "ms-settings:privacy-microphone").
pub fn open(target: &str) {
    let _ = Command::new("explorer").arg(target).spawn();
}

/// Where test recordings go: Music\Voice Changer.
pub fn recordings_dir() -> std::path::PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| std::path::PathBuf::from(h).join("Music").join("Voice Changer"))
        .unwrap_or_else(std::env::temp_dir)
}
