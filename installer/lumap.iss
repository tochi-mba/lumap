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
Name: "desktopicon"; Description: "Put a lumap icon on the desktop"; GroupDescription: "After installing:"; Flags: unchecked
Name: "associate"; Description: "Open my shows in lumap when I double-click them"; GroupDescription: "After installing:"; Flags: checkedonce
Name: "firewall"; Description: "Let phones on my home network reach lumap (needed for the phone remote)"; GroupDescription: "After installing:"; Flags: unchecked
Name: "addtopath"; Description: "For developers: use lumap from a command window"; GroupDescription: "After installing:"; Flags: unchecked
Name: "startup"; Description: "When this computer starts, put the last show on the wall (for a permanent installation)"; GroupDescription: "After installing:"; Flags: unchecked

[Files]
Source: "prepare-upgrade.ps1"; Flags: dontcopy
Source: "{#Source}\lumap\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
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

; Shows (.lumap.toml) open in lumap when asked for. Windows looks only at what follows the last
; dot, .toml, which text editors use too. So with the task ticked lumap opens .toml files on a
; double-click only when nothing else on this computer does; an editor already chosen for them
; stays, and lumap is in Explorer's "Open with". Everything is per user.
[Registry]
Root: HKA; Subkey: "Software\Classes\lumap.project"; ValueType: string; ValueData: "lumap project"; Flags: uninsdeletekey; Tasks: associate
Root: HKA; Subkey: "Software\Classes\lumap.project"; ValueType: string; ValueName: "FriendlyTypeName"; ValueData: "lumap project"; Tasks: associate
Root: HKA; Subkey: "Software\Classes\lumap.project\DefaultIcon"; ValueType: string; ValueData: "{app}\{#AppExe},0"; Tasks: associate
Root: HKA; Subkey: "Software\Classes\lumap.project\shell\open\command"; ValueType: string; ValueData: """{app}\{#AppExe}"" ""%1"""; Tasks: associate
Root: HKA; Subkey: "Software\Classes\.toml\OpenWithProgids"; ValueType: string; ValueName: "lumap.project"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associate
; Taken away again by CurUninstallStepChanged, and only while it still names lumap.
Root: HKA; Subkey: "Software\Classes\.toml"; ValueType: string; ValueData: "lumap.project"; Tasks: associate; Check: NothingOpensToml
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
; Optional Private-network firewall rule when ticked by the installer user.
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoLogo -NoProfile -NonInteractive -WindowStyle Hidden -Command ""Start-Process netsh -ArgumentList 'advfirewall firewall add rule name=\""lumap Phone Remote\"" dir=in action=allow program=\""{app}\{#AppExe}\"" profile=private enable=yes' -Verb RunAs -WindowStyle Hidden -Wait"""; Flags: waituntilterminated runhidden; Tasks: firewall
; An update started from inside lumap installs silently, then opens it again.
Filename: "{app}\{#AppExe}"; Flags: nowait; Check: RelaunchAfterUpdate

[UninstallRun]
RunOnceId: "RemoveFirewallRule"; Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoLogo -NoProfile -NonInteractive -WindowStyle Hidden -Command ""if (Get-NetFirewallRule -DisplayName 'lumap Phone Remote' -ErrorAction SilentlyContinue) {{ Start-Process netsh -ArgumentList 'advfirewall firewall delete rule name=\""lumap Phone Remote\""' -Verb RunAs -WindowStyle Hidden -Wait }"""; Flags: runhidden

[Code]
const
  EnvironmentKey = 'Environment';
  TomlKey = 'Software\Classes\.toml';
  // What prepare-upgrade.ps1 answers.
  LumapReady = 0;
  LumapLive = 10;
  LumapOpen = 11;
  LumapStillOpen = 12;
  LumapCannotSay = 13;
  ShowIsLive = 'A show is live on the projector. Stop the show first, then install.';
  StillOpen = 'lumap is still open. It may be asking whether to save your work: answer it in lumap''s window, then install again.';

// lumap passes /relaunch=1 when it installs an update of itself.
function RelaunchAfterUpdate: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:relaunch|0}') = '1');
end;

// No program is registered to open .toml files, for this user or for everyone.
function NothingOpensToml: Boolean;
var
  Opens: String;
begin
  Result := not RegQueryStringValue(HKCR, '.toml', '', Opens) or (Opens = '');
end;

// Runs prepare-upgrade.ps1 on the installed copy and gives its answer, or -1 when it cannot run.
function PrepareUpgrade(Options: String): Integer;
var
  Arguments: String;
  ResultCode: Integer;
begin
  ExtractTemporaryFile('prepare-upgrade.ps1');
  Arguments := ExpandConstant('-NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "{tmp}\prepare-upgrade.ps1" -InstallDirectory "{app}" ') + Options;
  if not Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
    Arguments, '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
    ResultCode := -1;
  Result := ResultCode;
  Log('prepare-upgrade.ps1 ' + Options + ' answered ' + IntToStr(Result));
end;

// Asks before an open lumap is closed. Cancel comes first because a task dialog's first button
// is the one Enter presses.
function MayCloseLumap(CannotSay: Boolean): Boolean;
var
  Text: String;
begin
  Text := 'If you have unsaved work, lumap asks about it first.';
  if CannotSay then
    Text := Text + #13#10#13#10 + 'If a show is on the projector, choose Cancel and stop the show first.';
  Result := TaskDialogMsgBox('lumap is running. Close it and go on?', Text, mbConfirmation,
    MB_YESNO, ['Cancel', 'Close lumap and install'], 0) = IDNO;
end;

// With a person at the wizard, an open lumap is asked about on the last page before installing,
// which stays up when the answer is no: stop the show, or save, and press Install again.
// A silent install asks nobody; PrepareToInstall refuses for it.
function NextButtonClick(CurPageID: Integer): Boolean;
var
  Found: Integer;
begin
  Result := True;
  if (CurPageID <> wpReady) or WizardSilent then
    exit;
  Found := PrepareUpgrade('-Look');
  if (Found = LumapOpen) or (Found = LumapCannotSay) then
  begin
    if not MayCloseLumap(Found = LumapCannotSay) then
    begin
      Result := False;
      exit;
    end;
    Found := PrepareUpgrade('-WaitSeconds 15');
  end;
  if Found = LumapLive then
  begin
    MsgBox(ShowIsLive, mbError, MB_OK);
    Result := False;
  end
  else if Found = LumapStillOpen then
  begin
    MsgBox(StillOpen, mbInformation, MB_OK);
    Result := False;
  end;
end;

// Closes the installed copy before its files are replaced, or says why nothing is installed.
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  case PrepareUpgrade('') of
    LumapReady: Result := '';
    LumapLive: Result := ShowIsLive;
    LumapStillOpen: Result := StillOpen;
  else
    Result := 'Could not close the installed lumap. Close it and retry. No files have been replaced.';
  end;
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
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('addtopath') then
    EnvAddPath(ExpandConstant('{app}'));
end;

// Settings, saved rooms and the rest of what lumap keeps outlive the app on purpose, so removing
// them is asked for rather than assumed. A silent uninstall asks nobody and keeps them, unless it
// was started with /deletesettings=1.
function DeleteSettingsToo(Settings, Downloads: String): Boolean;
var
  Folders: String;
begin
  if UninstallSilent then
  begin
    Result := ExpandConstant('{param:deletesettings|0}') = '1';
    exit;
  end;
  Folders := '';
  if DirExists(Settings) then
    Folders := Settings + #13#10;
  if DirExists(Downloads) then
    Folders := Folders + Downloads + #13#10;
  // Keep comes first because a task dialog's first button is the one Enter presses.
  Result := TaskDialogMsgBox('Keep your settings and saved rooms?',
    'Shows you saved yourself are not touched either way.' + #13#10#13#10 +
    'Deleting takes away your settings, your saved rooms and their scans, a show you have not saved, and the voices, web page sign-ins, updates and logs lumap keeps. It cannot be undone: a deleted room has to be scanned again.' + #13#10#13#10 +
    'They are in:' + #13#10 + Folders,
    mbConfirmation, MB_YESNO, ['Keep', 'Delete them'], 0) = IDNO;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Settings, Downloads, Opens: String;
begin
  if CurUninstallStep <> usPostUninstall then
    exit;

  EnvRemovePath(ExpandConstant('{app}'));

  if RegQueryStringValue(HKA, TomlKey, '', Opens) and (Opens = 'lumap.project') then
  begin
    RegDeleteValue(HKA, TomlKey, '');
    RegDeleteKeyIfEmpty(HKA, TomlKey + '\OpenWithProgids');
    RegDeleteKeyIfEmpty(HKA, TomlKey);
  end;

  Settings := ExpandConstant('{userappdata}\{#AppName}');
  Downloads := ExpandConstant('{localappdata}\{#AppName}');
  if not DirExists(Settings) and not DirExists(Downloads) then
    exit;
  if DeleteSettingsToo(Settings, Downloads) then
  begin
    DelTree(Settings, True, True, True);
    DelTree(Downloads, True, True, True);
  end;
end;
