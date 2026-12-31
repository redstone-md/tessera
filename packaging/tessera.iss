; SPDX-License-Identifier: GPL-3.0-only
; Copyright (C) 2026 Tessera contributors.
;
; The installer of Tessera, for Inno Setup 6. It installs for the user who
; runs it, without administrator rights, into a directory Tessera may write
; to, so that Tessera can update itself there. From the root of the
; repository, with the files of a release gathered in dist\tessera:
;
;   iscc /DVersion=0.6.2 packaging\tessera.iss

#ifndef Version
  #error Pass the version, as /DVersion=0.6.2
#endif
#ifndef Files
  #define Files "..\dist\tessera"
#endif

[Setup]
; Names the entry of installed applications, whose version Tessera keeps
; (platform/win32/installation.rs).
AppId=Tessera
AppName=Tessera
UninstallDisplayName=Tessera
AppVersion={#Version}
AppPublisher=Tessera contributors
AppPublisherURL=https://github.com/redstone-md/tessera
AppSupportURL=https://github.com/redstone-md/tessera/issues
AppUpdatesURL=https://github.com/redstone-md/tessera/releases
DefaultDirName={localappdata}\Programs\Tessera
DisableDirPage=auto
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
MinVersion=10.0.22000
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\crates\tessera\tessera.ico
UninstallDisplayIcon={app}\tessera.exe
WizardStyle=modern
WizardSmallImageFile=wizard.bmp
Compression=lzma2/max
SolidCompression=yes
OutputDir=..\dist
OutputBaseFilename=tessera-setup
; Tessera is asked to quit below; the Restart Manager would ask about the
; programs whose files it only shows.
CloseApplications=no
ShowLanguageDialog=auto

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "uk"; MessagesFile: "compiler:Languages\Ukrainian.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"

[CustomMessages]
en.SignIn=Start Tessera with Windows
ru.SignIn=Запускать Tessera вместе с Windows
uk.SignIn=Запускати Tessera разом із Windows
de.SignIn=Tessera mit Windows starten
es.SignIn=Iniciar Tessera con Windows
fr.SignIn=Démarrer Tessera avec Windows
en.StillRuns=Tessera is still running. Quit it and try again.
ru.StillRuns=Tessera ещё работает. Закройте её и попробуйте снова.
uk.StillRuns=Tessera ще працює. Закрийте її та спробуйте знову.
de.StillRuns=Tessera läuft noch. Beenden Sie es und versuchen Sie es erneut.
es.StillRuns=Tessera sigue en ejecución. Ciérrela e inténtelo de nuevo.
fr.StillRuns=Tessera est encore en cours d’exécution. Quittez-la et réessayez.
en.DropSettings=Delete your Tessera settings, themes and extensions as well?
ru.DropSettings=Удалить также ваши настройки, темы и расширения Tessera?
uk.DropSettings=Видалити також ваші налаштування, теми й розширення Tessera?
de.DropSettings=Auch Ihre Einstellungen, Designs und Erweiterungen von Tessera löschen?
es.DropSettings=¿Eliminar también sus ajustes, temas y extensiones de Tessera?
fr.DropSettings=Supprimer aussi vos réglages, thèmes et extensions de Tessera ?

[Tasks]
Name: "signin"; Description: "{cm:SignIn}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Files}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
; Asks a Tessera that runs to quit, wherever it lies.
Source: "{#Files}\tessera.exe"; Flags: dontcopy

[Icons]
Name: "{autoprograms}\Tessera"; Filename: "{app}\tessera.exe"
Name: "{autodesktop}\Tessera"; Filename: "{app}\tessera.exe"; Tasks: desktopicon

[Registry]
; The value Tessera's own switch in its settings writes.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Tessera"; ValueData: """{app}\tessera.exe"""; Tasks: signin
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "Tessera"; ValueType: none; Flags: deletevalue; Tasks: not signin

[Run]
Filename: "{app}\tessera.exe"; Description: "{cm:LaunchProgram,Tessera}"; Flags: nowait postinstall skipifsilent
; Installed without questions, it runs again only where it ran before.
Filename: "{app}\tessera.exe"; Flags: nowait skipifnotsilent; Check: DidRun

[UninstallDelete]
; What an update of Tessera itself leaves beside the program.
Type: files; Name: "{app}\tessera.exe.old"
Type: files; Name: "{app}\tessera.exe.new"

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  ShellKey = 'Software\Microsoft\Windows NT\CurrentVersion\Winlogon';
  LinksKey = 'Software\Classes\tessera';
  { What a running Tessera holds (platform/win32/installation.rs). }
  Running = 'Tessera.Session';
  { Tenths of a second it is given to quit. }
  Patience = 100;

var
  { Whether a Tessera ran when the installation began. }
  Ran: Boolean;

function DidRun: Boolean;
begin
  Result := Ran;
end;

function Tell(Program_, Words: String): Boolean;
var
  Code: Integer;
begin
  Result := Exec(Program_, Words, '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
end;

{ Asks the running Tessera to quit, and says whether none runs any more. }
function QuitTessera(Program_: String): Boolean;
var
  Waited: Integer;
begin
  { Nobody answers where none runs. }
  if Tell(Program_, 'quit') then
    Sleep(500);
  Waited := 0;
  while CheckForMutexes(Running) and (Waited < Patience) do
  begin
    Sleep(100);
    Waited := Waited + 1;
  end;
  Result := not CheckForMutexes(Running);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Ran := CheckForMutexes(Running);
  ExtractTemporaryFile('tessera.exe');
  if not QuitTessera(ExpandConstant('{tmp}\tessera.exe')) then
    Result := CustomMessage('StillRuns');
end;

{ Over an installed Tessera the box shows what its settings say now, not
  what was chosen when it was installed. }
procedure CurPageChanged(Page: Integer);
var
  Installed: String;
begin
  if (Page = wpSelectTasks) and RegQueryStringValue(HKCU,
    'Software\Microsoft\Windows\CurrentVersion\Uninstall\Tessera_is1',
    'InstallLocation', Installed) then
  begin
    if RegValueExists(HKCU, RunKey, 'Tessera') then
      WizardSelectTasks('signin')
    else
      WizardSelectTasks('!signin');
  end;
end;

{ Whether the value names the program that is being removed, and not
  another Tessera. }
function NamesOwn(Key, Name: String): Boolean;
var
  Value: String;
begin
  Result := RegQueryStringValue(HKCU, Key, Name, Value) and
    (Pos(Lowercase(ExpandConstant('{app}\tessera.exe')), Lowercase(Value)) > 0);
end;

function InitializeUninstall: Boolean;
begin
  Result := QuitTessera(ExpandConstant('{app}\tessera.exe'));
  if not Result then
    SuppressibleMsgBox(CustomMessage('StillRuns'), mbError, MB_OK, IDOK);
end;

{ Gives back to Windows what it was told to hand to this Tessera: without
  the program the next session would have no shell. }
procedure GiveBack;
var
  Own: String;
begin
  Own := ExpandConstant('{app}\tessera.exe');
  if NamesOwn(ShellKey, 'Shell') then
    Tell(Own, 'shell revert');
  if NamesOwn('Software\Classes\Directory\shell\open\command', '') then
    Tell(Own, 'files revert');
  if NamesOwn(LinksKey + '\shell\open\command', '') then
    RegDeleteKeyIncludingSubkeys(HKCU, LinksKey);
  if NamesOwn(RunKey, 'Tessera') then
    RegDeleteValue(HKCU, RunKey, 'Tessera');
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Settings: String;
begin
  if Step = usUninstall then
    GiveBack;
  if Step = usPostUninstall then
  begin
    Settings := ExpandConstant('{userappdata}\tessera');
    if DirExists(Settings) and (SuppressibleMsgBox(CustomMessage('DropSettings'),
      mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES) then
      DelTree(Settings, True, True, True);
  end;
end;
