[Setup]
AppId={{0F937581-2A02-447B-AF9D-6D33F28A31CB}
AppName=Ravenotch
AppVersion={#AppVersion}
AppPublisher=xzhrael
AppPublisherURL=https://github.com/xzhrael/ravenotch
AppSupportURL=https://github.com/xzhrael/ravenotch
AppUpdatesURL=https://github.com/xzhrael/ravenotch/releases
VersionInfoVersion={#AppVersion}.0
DefaultDirName={localappdata}\Programs\Ravenotch
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
DisableProgramGroupPage=yes
WizardStyle=modern
SetupIconFile=..\assets\ravenotch.ico
UninstallDisplayIcon={app}\Ravenotch.exe
OutputDir=..\dist
OutputBaseFilename=Ravenotch-{#AppVersion}-Setup-x64
Compression=lzma2
SolidCompression=yes
AppMutex=Local\Ravenotch.Instance

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\target\package\release\ravenotch.exe"; DestDir: "{app}"; DestName: "Ravenotch.exe"; Flags: ignoreversion
Source: "..\assets\fonts\OFL.txt"; DestDir: "{app}"; DestName: "Inter-OFL.txt"; Flags: ignoreversion
Source: "..\assets\*-MIT.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Ravenotch"; Filename: "{app}\Ravenotch.exe"
Name: "{userdesktop}\Ravenotch"; Filename: "{app}\Ravenotch.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Ravenotch.exe"; Description: "Open Ravenotch"; Flags: nowait postinstall skipifsilent

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  RunKey, Command: String;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    RunKey := 'Software\Microsoft\Windows\CurrentVersion\Run';
    if RegQueryStringValue(HKCU, RunKey, 'Ravenotch', Command) then
      if CompareText(Command, '"' + ExpandConstant('{app}\Ravenotch.exe') + '"') = 0 then
        RegDeleteValue(HKCU, RunKey, 'Ravenotch');
  end;
end;
