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
UninstallDisplayIcon={app}\voice.exe
CloseApplications=yes

[Tasks]
Name: desktopicon; Description: "Create a desktop shortcut"

[Files]
Source: "target\release\voice.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Voice Changer"; Filename: "{app}\voice.exe"
Name: "{autodesktop}\Voice Changer"; Filename: "{app}\voice.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\voice.exe"; Description: "Start Voice Changer"; Flags: nowait postinstall skipifsilent
Filename: "https://vb-audio.com/Cable/"; Description: "Open VB-Audio Virtual Cable download (needed for Discord/games)"; Flags: shellexec postinstall skipifsilent unchecked

[UninstallDelete]
Type: files; Name: "{app}\voice.old"
