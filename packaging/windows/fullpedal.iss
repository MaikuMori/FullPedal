; Per-user installer: iscc /DVersion=0.1.0 /DArch=x64 /DExe=path\to\fullpedal.exe
; /DNotices=path\to\THIRD-PARTY-NOTICES.html fullpedal.iss
; Arch is x64 or arm64. The app updates by running a newer copy with /VERYSILENT /RELAUNCH=1.

#ifndef Version
  #error Pass /DVersion=
#endif
#ifndef Arch
  #error Pass /DArch=x64 or /DArch=arm64
#endif
#ifndef Exe
  #error Pass /DExe=
#endif
#ifndef Notices
  #error Pass /DNotices=
#endif

[Setup]
AppId={{0CA1FE18-BBE1-4427-B994-BBD5AFFF9FEF}
AppName=FullPedal
AppVersion={#Version}
AppVerName=FullPedal {#Version}
AppPublisher=Miks Kalnins
AppPublisherURL=https://github.com/MaikuMori/FullPedal
AppSupportURL=https://github.com/MaikuMori/FullPedal/issues
AppUpdatesURL=https://github.com/MaikuMori/FullPedal/releases
AppCopyright=Copyright (C) 2026 Miks Kalnins
VersionInfoVersion={#Version}
DefaultDirName={localappdata}\Programs\FullPedal
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
#if Arch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif
OutputDir=..\..\dist
OutputBaseFilename=FullPedal-{#Version}-windows-{#Arch}-setup
SetupIconFile=..\icons\fullpedal.ico
UninstallDisplayIcon={app}\FullPedal.exe
UninstallDisplayName=FullPedal
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=force
RestartApplications=no

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "FullPedal.exe"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "{#Notices}"; DestDir: "{app}"; DestName: "THIRD-PARTY-NOTICES.html"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\FullPedal"; Filename: "{app}\FullPedal.exe"

[Run]
Filename: "{app}\FullPedal.exe"; Description: "Open FullPedal"; Flags: nowait postinstall skipifsilent
Filename: "{app}\FullPedal.exe"; Flags: nowait; Check: Relaunching

[Code]
function Relaunching: Boolean;
begin
  Result := ExpandConstant('{param:RELAUNCH|0}') = '1';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RegDeleteValue(HKEY_CURRENT_USER, 'Software\Microsoft\Windows\CurrentVersion\Run', 'FullPedal');
end;
