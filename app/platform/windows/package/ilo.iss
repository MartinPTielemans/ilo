#ifndef FileVersion
  #error ISCC /DAppName=ilo /DProduct=<branding/product> /DAppPublisher=ilo /DAppVersion=0.1.0 /DFileVersion=<version.sh's> /DSource=<staged app> /DOutput=<dir> ilo.iss
#endif
#ifndef Suffix
  #define Suffix ""
#endif
#define ToastActivator "BF0AC29E-6375-476D-946E-0EBEB1F03DD4"

[Setup]
AppId=app.ilo.browser
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
VersionInfoVersion={#FileVersion}
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DefaultDirName={autopf}\{#AppName}
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableWelcomePage=yes
CloseApplications=force
SetupIconFile=Assets\ilo.ico
UninstallDisplayIcon={app}\ilo.ico
UninstallDisplayName={#AppName}
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputDir={#Output}
OutputBaseFilename={#AppName}-{#AppVersion}-x64-setup{#Suffix}

[Files]
Source: "{#Source}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[InstallDelete]
Type: files; Name: "{app}\WinSparkle.dll"
Type: files; Name: "{app}\WinSparkle-COPYING.txt"
Type: files; Name: "{app}\bin\{#AppName}.exe"

[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\ilo\Updates"

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\chrome.exe"; IconFilename: "{app}\ilo.ico"; AppUserModelID: "{code:BrowserModelId}"; AppUserModelToastActivatorCLSID: "{#ToastActivator}"

[Registry]
Root: HKCU; Subkey: "Software\Classes\IloHTML"; ValueType: string; ValueData: "ilo HTML Document"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\IloHTML\DefaultIcon"; ValueType: string; ValueData: "{app}\ilo.ico,0"
Root: HKCU; Subkey: "Software\Classes\IloHTML\shell\open\command"; ValueType: string; ValueData: """{app}\chrome.exe"" --single-argument %1"
Root: HKCU; Subkey: "Software\Classes\IloHTML\Application"; ValueType: string; ValueName: "ApplicationName"; ValueData: "{#AppName}"
Root: HKCU; Subkey: "Software\Classes\IloHTML\Application"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{app}\ilo.ico,0"
Root: HKCU; Subkey: "Software\Classes\IloHTML\Application"; ValueType: string; ValueName: "AppUserModelId"; ValueData: "{code:BrowserModelId}"
Root: HKCU; Subkey: "Software\Classes\IloPDF"; ValueType: string; ValueData: "ilo PDF Document"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\IloPDF\DefaultIcon"; ValueType: string; ValueData: "{app}\ilo.ico,0"
Root: HKCU; Subkey: "Software\Classes\IloPDF\shell\open\command"; ValueType: string; ValueData: """{app}\chrome.exe"" --single-argument %1"
Root: HKCU; Subkey: "Software\Classes\IloPDF\Application"; ValueType: string; ValueName: "ApplicationName"; ValueData: "{#AppName}"
Root: HKCU; Subkey: "Software\Classes\IloPDF\Application"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{app}\ilo.ico,0"
Root: HKCU; Subkey: "Software\Classes\IloPDF\Application"; ValueType: string; ValueName: "AppUserModelId"; ValueData: "{code:BrowserModelId}"
Root: HKCU; Subkey: "Software\ilo\Capabilities"; Flags: deletekey
Root: HKCU; Subkey: "Software\ilo\WinSparkle"; Flags: deletekey
Root: HKCU; Subkey: "Software\ilo\Updates"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\{#AppName}"; ValueType: string; ValueData: "{#AppName}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\{#AppName}\DefaultIcon"; ValueType: string; ValueData: "{app}\ilo.ico,0"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\{#AppName}\shell\open\command"; ValueType: string; ValueData: """{app}\chrome.exe"""
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\{#AppName}\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "{#AppName}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\{#AppName}\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "{#AppName}, an Arc-style browser"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\{#AppName}\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{app}\ilo.ico,0"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\{#AppName}\Capabilities\StartMenu"; ValueType: string; ValueName: "StartMenuInternet"; ValueData: "{#AppName}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\{#AppName}\Capabilities\URLAssociations"; ValueType: string; ValueName: "http"; ValueData: "IloHTML"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\{#AppName}\Capabilities\URLAssociations"; ValueType: string; ValueName: "https"; ValueData: "IloHTML"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\{#AppName}\Capabilities\FileAssociations"; ValueType: string; ValueName: ".htm"; ValueData: "IloHTML"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\{#AppName}\Capabilities\FileAssociations"; ValueType: string; ValueName: ".html"; ValueData: "IloHTML"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\{#AppName}\Capabilities\FileAssociations"; ValueType: string; ValueName: ".pdf"; ValueData: "IloPDF"
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "{#AppName}"; ValueData: "Software\Clients\StartMenuInternet\{#AppName}\Capabilities"; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\CLSID\{{{#ToastActivator}}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\CLSID\{{{#ToastActivator}}\LocalServer32"; ValueType: string; ValueData: """{app}\notification_helper.exe"""
Root: HKCU; Subkey: "Software\Classes\CLSID\{{{#ToastActivator}}\LocalServer32"; ValueType: string; ValueName: "ServerExecutable"; ValueData: "{app}\notification_helper.exe"

[Run]
Filename: "{app}\chrome.exe"; Description: "Open {#AppName}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\chrome.exe"; Flags: nowait; Check: Relaunching

[Code]
var
  ModelId: String;

function OpenProcess(Access: Cardinal; Inherit: Integer; ProcessId: Cardinal): THandle;
  external 'OpenProcess@kernel32.dll stdcall';
function WaitForSingleObject(Handle: THandle; Milliseconds: Cardinal): Cardinal;
  external 'WaitForSingleObject@kernel32.dll stdcall';
function CloseHandle(Handle: THandle): Integer;
  external 'CloseHandle@kernel32.dll stdcall';

function InitializeSetup: Boolean;
var
  Process: THandle;
begin
  Process := OpenProcess($00100000 { SYNCHRONIZE }, 0,
    StrToIntDef(ExpandConstant('{param:waitpid|0}'), 0));
  if Process <> 0 then begin
    WaitForSingleObject(Process, 60000);
    CloseHandle(Process);
  end;
  Result := True;
end;

function Relaunching: Boolean;
begin
  Result := ExpandConstant('{param:relaunch|0}') = '1';
end;

function BrowserModelId(Param: String): String;
var
  Output: TExecOutput;
  ResultCode, I, Start, Buffer, Bits: Integer;
  Line, Sid, Hash: String;
begin
  if ModelId = '' then begin
    Sid := '';
    if ExecAndCaptureOutput(ExpandConstant('{sys}\whoami.exe'), '/user /fo csv /nh', '',
        SW_SHOWNORMAL, ewWaitUntilTerminated, ResultCode, Output) and (ResultCode = 0) then
      for I := 0 to GetArrayLength(Output.StdOut) - 1 do begin
        Line := Output.StdOut[I];
        Start := Pos('"S-1-', Line);
        if Start > 0 then begin
          Sid := Copy(Line, Start + 1, Length(Line));
          Sid := Copy(Sid, 1, Pos('"', Sid) - 1);
        end;
      end;
    if Sid = '' then begin
      Log('No user SID from whoami, so the shortcut has no AppUserModelID.');
      Result := '';
      exit;
    end;
    Hash := LowerCase(GetMD5OfString(Sid));
    ModelId := '{#AppName}.';
    Buffer := 0;
    Bits := 0;
    for I := 0 to 15 do begin
      Buffer := ((Buffer shl 8) or ((Pos(Copy(Hash, I * 2 + 1, 1), '0123456789abcdef') - 1) shl 4)
        or (Pos(Copy(Hash, I * 2 + 2, 1), '0123456789abcdef') - 1)) and $FFFF;
      Bits := Bits + 8;
      while Bits >= 5 do begin
        ModelId := ModelId + Copy('ABCDEFGHIJKLMNOPQRSTUVWXYZ234567', ((Buffer shr (Bits - 5)) and 31) + 1, 1);
        Bits := Bits - 5;
      end;
    end;
    if Bits > 0 then
      ModelId := ModelId + Copy('ABCDEFGHIJKLMNOPQRSTUVWXYZ234567', ((Buffer shl (5 - Bits)) and 31) + 1, 1);
  end;
  Result := ModelId;
end;

function SendMessageTimeout(Window: HWND; Msg: Cardinal; WParam: Longint; LParam: String;
  Flags: Cardinal; Timeout: Cardinal; var Answer: Cardinal): Longint;
  external 'SendMessageTimeoutW@user32.dll stdcall';

function EntryIn(AgentFile: String): String;
var
  Lines: TArrayOfString;
  I: Integer;
begin
  Result := '';
  if LoadStringsFromFile(AgentFile, Lines) then
    for I := 0 to GetArrayLength(Lines) - 1 do
      if Copy(Lines[I], 1, 5) = 'path ' then
        Result := Copy(Lines[I], 6, Length(Lines[I]));
end;

function CommandEntry: String;
begin
  Result := EntryIn(ExpandConstant('{localappdata}\{#AppName}\User Data\{#Product}-command'));
  if Result = '' then
    Result := EntryIn(ExpandConstant('{localappdata}\{#AppName}\User Data\{#AppName}-command'));
end;

function PathWithout(Path, Entry: String; var Without: String): Boolean;
var
  Items: TArrayOfString;
  I, Start, Count, Last: Integer;
  Quoted, Ends: Boolean;
begin
  Count := 0;
  Start := 1;
  Quoted := False;
  for I := 1 to Length(Path) + 1 do begin
    Ends := I > Length(Path);
    if not Ends then
      if Path[I] = '"' then
        Quoted := not Quoted
      else
        Ends := (Path[I] = ';') and not Quoted;
    if Ends then begin
      SetArrayLength(Items, Count + 1);
      Items[Count] := Copy(Path, Start, I - Start);
      Count := Count + 1;
      Start := I + 1;
    end;
  end;
  Last := -1;
  for I := 0 to Count - 1 do
    if Items[I] = Entry then
      Last := I;
  Result := Last >= 0;
  Without := '';
  Start := 0;
  for I := 0 to Count - 1 do
    if I <> Last then begin
      if Start > 0 then
        Without := Without + ';';
      Without := Without + Items[I];
      Start := 1;
    end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Path, Entry, Without: String;
  Answer: Cardinal;
begin
  if CurUninstallStep <> usUninstall then
    exit;
  Entry := CommandEntry;
  if (Entry = '') or not RegQueryStringValue(HKCU, 'Environment', 'Path', Path) then
    exit;
  if not PathWithout(Path, Entry, Without) then
    exit;
  if Without = '' then
    RegDeleteValue(HKCU, 'Environment', 'Path')
  else
    RegWriteStringValue(HKCU, 'Environment', 'Path', Without);
  SendMessageTimeout($FFFF, $1A, 0, 'Environment', 2, 5000, Answer);
end;
