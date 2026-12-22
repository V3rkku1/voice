; Inno Setup script. CI builds it: ISCC /DVersion=x.y.z installer.iss -> dist\VoiceChangerSetup.exe
; Per-user install (no admin), so the in-app updater can replace voice.exe.
#ifndef Version
  #define Version "0.0.0"
#endif

[Setup]
AppId={{E6D0FCAF-671D-4DC6-A15B-5E5855D1FA27}
AppName=Voice Changer
AppVersion={#Version}
AppPublisher=v3rkku1
DefaultDirName={localappdata}\Programs\Voice Changer
DefaultGroupName=Voice Changer
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=dist
OutputBaseFilename=VoiceChangerSetup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupIconFile=assets\icon.ico
UninstallDisplayIcon={app}\voice.exe
CloseApplications=yes

[Tasks]
Name: desktopicon; Description: "Create a desktop shortcut"
Name: vbcable; Description: "Install VB-Audio Virtual Cable (free, needed for Discord/games). Downloaded from vb-audio.com; installing means you accept its license."; Flags: unchecked

[Files]
Source: "target\release\voice.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "target\release\DirectML.dll"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Voice Changer"; Filename: "{app}\voice.exe"
Name: "{autodesktop}\Voice Changer"; Filename: "{app}\voice.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\voice.exe"; Parameters: "--install-cable"; StatusMsg: "Installing virtual cable... click Yes on the Windows prompt."; Tasks: vbcable; Flags: waituntilterminated
Filename: "{app}\voice.exe"; Description: "Start Voice Changer"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\voice.old"
