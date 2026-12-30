; lumap - Windows installer (Inno Setup 6).
; Built by installer\build.ps1: ISCC /DAppVersion=<x.y.z> /DSource=<dist folder> lumap.iss
;
; Per-user install (no administrator prompt) into %LocalAppData%\Programs\lumap, with the
; bundled ffmpeg and hand models beside lumap.exe (where the app looks for them).
; Settings live in %APPDATA%\lumap; the uninstaller keeps them unless asked.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef Source
  #define Source "..\dist"
#endif

#define AppName "lumap"
#define AppExe "lumap.exe"

[Setup]
; The AppId never changes: it is how an upgrade finds the installation it replaces.
AppId={{7C1F0E8A-5B2D-4C33-9E61-2A7D4F0B8E55}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=REX Technologies
AppPublisherURL=https://tochi-mba.github.io/lumap/
AppSupportURL=https://github.com/tochi-mba/lumap/issues
AppUpdatesURL=https://github.com/tochi-mba/lumap/releases/latest
AppComments=Projection mapping you can trust on show day.
AppContact=https://github.com/tochi-mba/lumap/issues
VersionInfoDescription={#AppName} setup
VersionInfoProductName={#AppName}
VersionInfoCompany=REX Technologies
; A second installer would fight the first over the same files.
SetupMutex=LumapSetup
DefaultDirName={localappdata}\Programs\{#AppName}
LicenseFile=..\LICENSE.md
DisableDirPage=yes
DisableProgramGroupPage=yes
DefaultGroupName={#AppName}
PrivilegesRequired=lowest
OutputBaseFilename=lumap-Setup-{#AppVersion}
SetupIconFile=..\assets\lumap.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
WizardStyle=modern
Compression=lzma2/ultra64
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
CloseApplications=yes
RestartApplications=no
ChangesEnvironment=yes
ChangesAssociations=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Messages]
SelectTasksLabel2=Choose how {#AppName} should be set up, then click Next.%n%nIt installs for you only, without administrator rights, and brings its own ffmpeg for video, the user guides (docs folder) and the Unity, Godot and TouchDesigner starter packs (examples folder).
FinishedHeadingLabel=Ready for the wall
FinishedLabelNoIcons={#AppName} is installed. Plug in the projector, switch it on and start lumap. The welcome page does the rest.
FinishedLabel={#AppName} is installed. Plug in the projector, switch it on and start lumap. The welcome page does the rest.
ConfirmUninstall=Remove {#AppName} from this PC?%n%nYour projects and media are not touched.

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "After installing:"; Flags: unchecked
Name: "addtopath"; Description: "For developers: use lumap from a command window"; GroupDescription: "After installing:"; Flags: unchecked
Name: "firewall"; Description: "Let phones reach lumap through Windows Firewall (Private networks only)"; GroupDescription: "After installing:"; Flags: unchecked
Name: "associate"; Description: "Open .lumap.toml projects with lumap"; GroupDescription: "After installing:"; Flags: checkedonce
Name: "startup"; Description: "When this computer starts, put the last show on the wall (for a permanent installation)"; GroupDescription: "After installing:"; Flags: unchecked

[Files]
Source: "prepare-upgrade.ps1"; Flags: dontcopy
Source: "{#Source}\lumap\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\lumap\lumap-kinect-bridge.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\lumap\ffmpeg\*"; DestDir: "{app}\ffmpeg"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Source}\lumap\models\*"; DestDir: "{app}\models"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Source}\lumap\python\*"; DestDir: "{app}\python"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Source}\lumap\assistant\*"; DestDir: "{app}\assistant"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Source}\lumap\examples\*"; DestDir: "{app}\examples"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Source}\lumap\docs\*"; DestDir: "{app}\docs"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Source}\lumap\docs.html"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\lumap\styles.css"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\lumap\docs.css"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\lumap\app.js"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\lumap\docs.js"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\lumap\search.js"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\lumap\terms.js"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\lumap\terms.json"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\lumap\favicon.svg"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\lumap\fonts\*"; DestDir: "{app}\fonts"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Source}\lumap\images\*"; DestDir: "{app}\images"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Source}\lumap\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\lumap\CHANGELOG.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\lumap\LICENSE.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\lumap\NOTICE.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\lumap\THIRD-PARTY-LICENCES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\lumap\assets\fonts\LICENSE-Inter.txt"; DestDir: "{app}\assets\fonts"; Flags: ignoreversion
Source: "{#Source}\lumap\assets\library\*"; DestDir: "{app}\assets\library"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; IconFilename: "{app}\{#AppExe}"
Name: "{autoprograms}\{#AppName} - New show"; Filename: "{app}\{#AppExe}"; Parameters: "--new-show"; IconFilename: "{app}\{#AppExe}"; Comment: "Create a blank projection mapping show"
Name: "{autoprograms}\{#AppName} - Open show"; Filename: "{app}\{#AppExe}"; Parameters: "--open-show"; IconFilename: "{app}\{#AppExe}"; Comment: "Open an existing projection mapping show"
Name: "{autoprograms}\{#AppName} - Check for updates"; Filename: "{app}\{#AppExe}"; Parameters: "--check-updates"; IconFilename: "{app}\{#AppExe}"; Comment: "Check for verified lumap releases"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; IconFilename: "{app}\{#AppExe}"; Tasks: desktopicon

; .lumap.toml projects open in lumap when asked for. Everything is per user and offered, never
; imposed: lumap joins Explorer's "Open with", and the type's existing default is left alone
; unless the task is ticked.
[Registry]
Root: HKA; Subkey: "Software\Classes\lumap.project"; ValueType: string; ValueData: "lumap project"; Flags: uninsdeletekey; Tasks: associate
Root: HKA; Subkey: "Software\Classes\lumap.project"; ValueType: string; ValueName: "FriendlyTypeName"; ValueData: "lumap project"; Tasks: associate
Root: HKA; Subkey: "Software\Classes\lumap.project\DefaultIcon"; ValueType: string; ValueData: "{app}\{#AppExe},0"; Tasks: associate
Root: HKA; Subkey: "Software\Classes\lumap.project\shell\open\command"; ValueType: string; ValueData: """{app}\{#AppExe}"" ""%1"""; Tasks: associate
Root: HKA; Subkey: "Software\Classes\.toml\OpenWithProgids"; ValueType: string; ValueName: "lumap.project"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associate
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "lumap"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}\DefaultIcon"; ValueType: string; ValueData: "{app}\{#AppExe},0"
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}\shell\open\command"; ValueType: string; ValueData: """{app}\{#AppExe}"" ""%1"""
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}\SupportedTypes"; ValueType: string; ValueName: ".toml"; ValueData: ""
; Start with Windows: the same value lumap's Settings write (live_input::startup::VALUE_NAME),
; always the signed-in user's, so the two never start lumap twice. A show already chosen in
; Settings is kept; uninstalling takes the value away.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "lumap"; ValueData: """{app}\{#AppExe}"" show --start-up --restart-on-stall 30"; Flags: createvalueifdoesntexist uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\{#AppExe}"; Description: "Open {#AppName}"; Flags: nowait postinstall skipifsilent
; An update started from inside lumap installs silently, then opens it again.
Filename: "{app}\{#AppExe}"; Flags: nowait; Check: RelaunchAfterUpdate

[Code]
const
  EnvironmentKey = 'Environment';
  FirewallRuleName = 'lumap Phone Remote';
  FirewallRulesKey = 'SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules';

function HasFirewallRule: Boolean;
var
  Names: TArrayOfString;
  Value: String;
  I: Integer;
begin
  Result := False;
  if not RegGetValueNames(HKLM, FirewallRulesKey, Names) then
    exit;
  for I := 0 to GetArrayLength(Names) - 1 do
  begin
    if RegQueryStringValue(HKLM, FirewallRulesKey, Names[I], Value) and
      (Pos('|Name=' + FirewallRuleName + '|', '|' + Value + '|') > 0) then
    begin
      Result := True;
      exit;
    end;
  end;
end;

procedure RemoveFirewallRule;
var
  ErrorCode: Integer;
  Params: String;
begin
  if not HasFirewallRule then
    exit;
  Params := 'advfirewall firewall delete rule name="' + FirewallRuleName + '"';
  ShellExec('runas', ExpandConstant('{sys}\netsh.exe'), Params, '', SW_HIDE,
    ewWaitUntilTerminated, ErrorCode);
end;

procedure AddFirewallRule;
var
  ErrorCode: Integer;
  Params: String;
begin
  RemoveFirewallRule;
  Params := 'advfirewall firewall add rule name="' + FirewallRuleName +
    '" dir=in action=allow program="' + ExpandConstant('{app}\{#AppExe}') +
    '" profile=private enable=yes';
  ShellExec('runas', ExpandConstant('{sys}\netsh.exe'), Params, '', SW_HIDE,
    ewWaitUntilTerminated, ErrorCode);
end;

// lumap passes /relaunch=1 when it installs an update of itself.
function RelaunchAfterUpdate: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:relaunch|0}') = '1');
end;

// Stop the installed copy before its files are replaced.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Arguments, InstallDir: String;
  ResultCode: Integer;
begin
  Result := '';
  ExtractTemporaryFile('prepare-upgrade.ps1');
  InstallDir := RemoveBackslashUnlessRoot(ExpandConstant('{app}'));
  Arguments := ExpandConstant('-NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "{tmp}\prepare-upgrade.ps1" -InstallDirectory "') + InstallDir + '"';
  if not Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
    Arguments, '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
    Result := 'Could not start upgrade preparation. Close lumap and retry.';
  if (Result = '') and (ResultCode <> 0) then
    Result := 'Could not close the installed lumap. Close it and retry. No files have been replaced.';
end;

procedure EnvAddPath(Path: String);
var
  Paths: String;
begin
  if not RegQueryStringValue(HKCU, EnvironmentKey, 'Path', Paths) then
    Paths := '';
  if Pos(';' + Uppercase(Path) + ';', ';' + Uppercase(Paths) + ';') > 0 then
    exit;
  if (Paths <> '') and (Paths[Length(Paths)] <> ';') then
    Paths := Paths + ';';
  RegWriteExpandStringValue(HKCU, EnvironmentKey, 'Path', Paths + Path);
end;

procedure EnvRemovePath(Path: String);
var
  Paths, Rest, Seg, ResultPaths, TargetUpper: String;
  P: Integer;
  Changed: Boolean;
begin
  if not RegQueryStringValue(HKCU, EnvironmentKey, 'Path', Paths) then
    exit;
  TargetUpper := RemoveBackslashUnlessRoot(Uppercase(Path));
  Rest := Paths;
  ResultPaths := '';
  Changed := False;
  while Rest <> '' do
  begin
    P := Pos(';', Rest);
    if P = 0 then
    begin
      Seg := Rest;
      Rest := '';
    end
    else
    begin
      Seg := Copy(Rest, 1, P - 1);
      Delete(Rest, 1, P);
    end;
    if Seg <> '' then
    begin
      if RemoveBackslashUnlessRoot(Uppercase(Seg)) = TargetUpper then
        Changed := True
      else if ResultPaths = '' then
        ResultPaths := Seg
      else
        ResultPaths := ResultPaths + ';' + Seg;
    end;
  end;
  if Changed then
    RegWriteExpandStringValue(HKCU, EnvironmentKey, 'Path', ResultPaths);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    if WizardIsTaskSelected('addtopath') then
      EnvAddPath(ExpandConstant('{app}'));
    if WizardIsTaskSelected('firewall') then
      AddFirewallRule;
  end;
end;

// Settings and recent files outlive the app on purpose, so removing them is asked for rather
// than assumed, and never happens during a silent uninstall.
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  SettingsDirectory: String;
begin
  if CurUninstallStep <> usPostUninstall then
    exit;

  EnvRemovePath(ExpandConstant('{app}'));
  RemoveFirewallRule;
  SettingsDirectory := ExpandConstant('{userappdata}\{#AppName}');
  if not DirExists(SettingsDirectory) then
    exit;

  if UninstallSilent then
    exit;

  if MsgBox('Also delete your saved rooms, your unsaved show and your settings?' + #13#10 + #13#10 +
      'This cannot be undone. A deleted room has to be scanned again.' + #13#10 + #13#10 +
      'Choose No to keep them for the next time you install {#AppName}. Shows you saved yourself stay where they are.' + #13#10 + #13#10 +
      SettingsDirectory,
      mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
    DelTree(SettingsDirectory, True, True, True);
end;
