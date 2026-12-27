; Kempt-Setup.exe: a double-click installer for Windows. It does not install files itself: it unpacks the same files the
; PowerShell installer uses and runs install.ps1, so there is one install path, one uninstaller (Settings > Apps) and one set of fixes.
; Built by .github/workflows/release.yml (it writes setup-vars.iss with KVer and KStage first, then runs ISCC on this file).
; the version and the staging folder come from setup-vars.iss, which the release workflow writes just before compiling
; (command-line /D values such as 0.2.83 are read as a number by the preprocessor, and "Ver" is a name it already uses)
#include "setup-vars.iss"

[Setup]
AppName=Kempt
AppVersion={#KVer}
AppPublisher=Kempt
CreateAppDir=no
DisableProgramGroupPage=yes
Uninstallable=no
CreateUninstallRegKey=no
PrivilegesRequired=lowest
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=.
OutputBaseFilename=Kempt-Setup
SetupIconFile={#KStage}\kempt.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=no
RestartApplications=no

[Files]
Source: "{#KStage}\*"; DestDir: "{tmp}\kempt-files"; Flags: ignoreversion

[Run]
Filename: "{localappdata}\Programs\Kempt\kempt.exe"; Parameters: "gui"; Description: "Start Kempt"; Flags: postinstall nowait skipifsilent runminimized

[Code]
procedure CurStepChanged(CurStep: TSetupStep);
var
  rc: Integer;
  log, ps, script, tail: String;
  text: AnsiString;
begin
  if CurStep = ssPostInstall then
  begin
    WizardForm.StatusLabel.Caption := 'Installing Kempt: copying files, adding to PATH, creating the Start menu entry...';
    log := ExpandConstant('{tmp}\kempt-install.log');
    ps := ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe');
    script := ExpandConstant('{tmp}\kempt-files\install.ps1');
    if not Exec(ExpandConstant('{cmd}'), '/C ""' + ps + '" -NoProfile -ExecutionPolicy Bypass -File "' + script + '" -ContextMenu -Yes > "' + log + '" 2>&1"', '', SW_HIDE, ewWaitUntilTerminated, rc) then
      rc := 1;
    if rc <> 0 then
    begin
      tail := '';
      if LoadStringFromFile(log, text) then
      begin
        tail := String(text);
        if Length(tail) > 700 then tail := Copy(tail, Length(tail) - 699, 700);
      end;
      MsgBox('Kempt could not be installed (code ' + IntToStr(rc) + ').' + #13#10#13#10 + tail + #13#10#13#10 + 'If Kempt is running, close it and run this again.', mbError, MB_OK);
      Abort;
    end;
  end;
end;
