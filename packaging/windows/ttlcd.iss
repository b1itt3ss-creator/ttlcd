; Windows installer for ttlcd (Inno Setup 6).
; Build: packaging\make-installer.ps1  (or: ISCC.exe /DAppVersion=x.y.z packaging\windows\ttlcd.iss)
; Needs target\release\ttlcd.exe and vendor\windows\{ffmpeg.exe,sensores\}.
;
; Installs per user (no admin) in %LOCALAPPDATA%\Programs\ttlcd; the setup can also install for
; all users. "Start with Windows" writes the same HKCU Run value ("ttlcd") that the checkbox in
; ttlcd's settings uses, so both stay in sync.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#define Root ".."

[Setup]
AppId={{6C1E9B0A-3F7D-4C55-9A2E-7D1B8E4F2A61}
AppName=ttlcd
AppVersion={#AppVersion}
AppVerName=ttlcd {#AppVersion}
AppPublisher=b1itt3ss-creator
AppPublisherURL=https://github.com/b1itt3ss-creator/ttlcd
AppComments=Thermaltake LCD
DefaultDirName={autopf}\ttlcd
DefaultGroupName=ttlcd
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#Root}\..\dist
OutputBaseFilename=ttlcd-{#AppVersion}-windows-x64-setup
SetupIconFile=ttlcd.ico
UninstallDisplayIcon={app}\ttlcd.ico
UninstallDisplayName=ttlcd
LicenseFile={#Root}\..\LICENSE
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
ptbr.Autostart=Iniciar o ttlcd junto com o Windows (transmite para o painel sem abrir janela)
en.Autostart=Start ttlcd with Windows (streams to the panel without a window)
ptbr.Desktop=Criar atalho na área de trabalho
en.Desktop=Create a desktop shortcut
ptbr.Extra=Opções:
en.Extra=Options:
ptbr.Launch=Abrir o ttlcd agora
en.Launch=Open ttlcd now
ptbr.CloseOriginal=Feche o TT LCD Screen oficial: só um programa pode usar o painel.
en.CloseOriginal=Close the original TT LCD Screen: only one program can use the panel.

[Tasks]
Name: "autostart"; Description: "{cm:Autostart}"; GroupDescription: "{cm:Extra}"
Name: "desktop"; Description: "{cm:Desktop}"; GroupDescription: "{cm:Extra}"; Flags: unchecked

[Files]
Source: "{#Root}\..\target\release\ttlcd.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Root}\..\vendor\windows\ffmpeg.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Root}\..\vendor\windows\sensores\*"; DestDir: "{app}\sensores"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "ttlcd.ico"; DestDir: "{app}"
Source: "{#Root}\..\README.md"; DestDir: "{app}"
Source: "{#Root}\..\README.pt-BR.md"; DestDir: "{app}"
Source: "{#Root}\..\LICENSE"; DestDir: "{app}"
Source: "{#Root}\..\THIRD-PARTY-NOTICES.md"; DestDir: "{app}"
Source: "{#Root}\..\LICENSES\*"; DestDir: "{app}\LICENSES"
Source: "{#Root}\..\docs\PROTOCOL.md"; DestDir: "{app}\docs"
Source: "{#Root}\..\docs\PROTOCOL.pt-BR.md"; DestDir: "{app}\docs"

[Icons]
Name: "{autoprograms}\ttlcd"; Filename: "{app}\ttlcd.exe"; IconFilename: "{app}\ttlcd.ico"; Comment: "Thermaltake LCD"
Name: "{autodesktop}\ttlcd"; Filename: "{app}\ttlcd.exe"; IconFilename: "{app}\ttlcd.ico"; Tasks: desktop

[Registry]
; per user even when installed for all users: it is the value ttlcd's own checkbox reads
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "ttlcd"; ValueData: """{app}\ttlcd.exe"" --headless"; Tasks: autostart; Flags: uninsdeletevalue

[Run]
Filename: "{app}\ttlcd.exe"; Description: "{cm:Launch}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: dirifempty; Name: "{app}"

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  LhmTask = 'ttlcd LibreHardwareMonitor';

function Exec0(const Cmd, Params: String): Boolean;
var Code: Integer;
begin
  Result := Exec(Cmd, Params, '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
end;

{ Stops ttlcd (politely, then by force) and the LibreHardwareMonitor that ttlcd started, which
  runs elevated, so it may take one UAC prompt. Its files would otherwise stay locked. }
procedure StopTtlcd(const Dir: String);
var Code: Integer;
begin
  if FileExists(Dir + '\ttlcd.exe') then
    Exec(Dir + '\ttlcd.exe', 'ctl quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Sleep(800);
  Exec0(ExpandConstant('{sys}\taskkill.exe'), '/F /IM ttlcd.exe');
  if not Exec0(ExpandConstant('{sys}\taskkill.exe'), '/F /IM LibreHardwareMonitor.exe') then
    ShellExec('runas', ExpandConstant('{sys}\taskkill.exe'), '/F /IM LibreHardwareMonitor.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopTtlcd(ExpandConstant('{app}'));
  Result := '';
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  { reinstall without the option: take an old autostart away too }
  if (CurStep = ssPostInstall) and not WizardIsTaskSelected('autostart') then
    RegDeleteValue(HKCU, RunKey, 'ttlcd');
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpFinished then
    WizardForm.FinishedLabel.Caption := WizardForm.FinishedLabel.Caption + #13#10#13#10 + CustomMessage('CloseOriginal');
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var Code: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    StopTtlcd(ExpandConstant('{app}'));
    RegDeleteValue(HKCU, RunKey, 'ttlcd');
    { the CPU-temperature logon task was created elevated; deleting it needs admin too }
    if Exec0(ExpandConstant('{sys}\schtasks.exe'), '/Query /TN "' + LhmTask + '"') then
      if not Exec0(ExpandConstant('{sys}\schtasks.exe'), '/Delete /F /TN "' + LhmTask + '"') then
        ShellExec('runas', ExpandConstant('{sys}\schtasks.exe'), '/Delete /F /TN "' + LhmTask + '"', '', SW_HIDE, ewWaitUntilTerminated, Code);
  end;
end;
