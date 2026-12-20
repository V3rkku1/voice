// Windows helpers via built-in tools (PowerShell, reg, curl). Skipped: winreg/windows crates.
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
