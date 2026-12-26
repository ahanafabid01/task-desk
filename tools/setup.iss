; The installer. build.cmd compiles it with Inno Setup and passes the version.
#ifndef VERSION
  #error Run build.cmd, which passes the version.
#endif
#define Hook "SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe"

[Setup]
AppId=TaskDesk
AppName=Task Desk
AppVersion={#VERSION}
AppVerName=Task Desk {#VERSION}
AppPublisher=Task Desk
VersionInfoVersion={#VERSION}
SourceDir=..
OutputDir=.
OutputBaseFilename=TaskDeskSetup
SetupIconFile=tools\app.ico
UninstallDisplayIcon={app}\TaskDesk.exe
SetupArchitecture=x64
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
; For all users in Program Files. "/CURRENTUSER" installs without administrator rights, but then cannot replace Task Manager.
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=commandline
DefaultDirName={autopf}\Task Desk
DisableProgramGroupPage=yes
DisableWelcomePage=no
; An update keeps what is there and offers the extras unticked.
UsePreviousTasks=no
UsedUserAreasWarning=no
SetupMutex=TaskDeskSetup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern dynamic windows11
WizardImageFile=tools\setup-light.png
WizardImageFileDynamicDark=tools\setup-dark.png
WizardSmallImageFile=tools\setup-icon.png
WizardSmallImageFileDynamicDark=tools\setup-icon.png

[Messages]
WelcomeLabel2=This will install [name/ver] on your computer.%n%nTask Desk shows what is running on your PC and how busy it is, and can take the place of Windows Task Manager.
FinishedLabel=Task Desk is installed. Open it from the Start menu.%n%nTo remove it, go to Settings > Apps > Installed apps.

[Tasks]
Name: desktop; Description: "Create a desktop shortcut"; GroupDescription: "Shortcuts:"; Flags: unchecked
Name: replace; Description: "Open Task Desk instead of Windows Task Manager (also with Ctrl+Shift+Esc)"; GroupDescription: "Windows Task Manager:"; Flags: unchecked; Check: CanReplace

[Files]
Source: "TaskDesk.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Task Desk"; Filename: "{app}\TaskDesk.exe"; Comment: "See what is running on this PC"
Name: "{autodesktop}\Task Desk"; Filename: "{app}\TaskDesk.exe"; Tasks: desktop

[Registry]
Root: HKCU; Subkey: "Software\TaskDesk"; Flags: dontcreatekey uninsdeletekey

[Run]
Filename: "{app}\TaskDesk.exe"; Parameters: "--replace"; StatusMsg: "Replacing Windows Task Manager..."; Tasks: replace
Filename: "{app}\TaskDesk.exe"; Description: "Open Task Desk now"; Flags: postinstall nowait skipifsilent

[Code]
{ Windows gives whatever replaces Task Manager administrator rights without asking, so it has to be in Program Files.
  Not offered when Task Desk or another program already replaces it. }
function CanReplace: Boolean;
var Used: String;
begin
  Result := IsAdminInstallMode and (Pos(Lowercase(ExpandConstant('{commonpf64}\')), Lowercase(AddBackslash(WizardDirValue))) = 1)
    and not (RegQueryStringValue(HKLM64, '{#Hook}', 'Debugger', Used) and (Trim(Used) <> ''));
end;

procedure CloseTaskDesk;
var I: Integer; W: HWND;
begin
  for I := 1 to 25 do begin
    W := FindWindowByClassName('TaskDesk');
    if W = 0 then Exit;
    PostMessage(W, $10, 0, 0);
    Sleep(200);
  end;
  SuppressibleMsgBox('Task Desk is still open. Close it, then uninstall again.', mbError, MB_OK, IDOK);
  Abort;
end;

{ Has to work before the program goes: otherwise Windows would look for a Task Manager that is no longer there. }
procedure GiveBackTaskManager;
var Used: String;
begin
  if not RegQueryStringValue(HKLM64, '{#Hook}', 'Debugger', Used) then Exit;
  if CompareText(Used, '"' + ExpandConstant('{app}\TaskDesk.exe') + '"') <> 0 then Exit;
  if not RegDeleteValue(HKLM64, '{#Hook}', 'Debugger') then begin
    SuppressibleMsgBox('Windows Task Manager could not be turned back on, so Task Desk was not removed. Uninstall again as an administrator.', mbError, MB_OK, IDOK);
    Abort;
  end;
  RegDeleteKeyIfEmpty(HKLM64, '{#Hook}');
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step = usAppMutexCheck then begin CloseTaskDesk; GiveBackTaskManager; end;
end;
