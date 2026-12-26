; Instalador de Liquid Dock (Inno Setup 6). Se instala solo para el usuario, sin permisos de administrador.
; ISCC.exe /DExe=ruta\a\liquid-dock.exe instalador\liquid-dock.iss
#ifndef Exe
  #define Exe "..\target\release\liquid-dock.exe"
#endif
#define Version GetVersionNumbersString(Exe)

[Setup]
; El mismo AppId que cuando se llamaba Vitral (hasta la 0.3), para poder sustituirlo.
AppId={{6B0E2C52-6C0B-4E0E-9C1B-5D3F7A9E1B17}
AppName=Liquid Dock
AppVersion={#Copy(Version, 1, RPos(".", Version) - 1)}
AppPublisher=CarlosAlvarez96
AppPublisherURL=https://github.com/CarlosAlvarez96/liquid-dock
DefaultDirName={autopf}\LiquidDock
UsePreviousAppDir=no
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=no
PrivilegesRequired=lowest
MinVersion=10.0.22000
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\assets\liquid-dock.ico
UninstallDisplayIcon={app}\liquid-dock.exe
UninstallDisplayName=Liquid Dock
WizardStyle=modern
CloseApplications=no
UsePreviousTasks=no
ShowLanguageDialog=yes
Compression=lzma2/max
SolidCompression=yes
OutputDir=..\dist
OutputBaseFilename=Instalar-Liquid-Dock

[Languages]
; La primera es la que se ofrece si Windows está en otro idioma. Los nombres son los de `idiomas\*.json`.
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "pt"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "it"; MessagesFile: "compiler:Languages\Italian.isl"

[Messages]
en.WelcomeLabel2=Liquid Dock replaces the Windows taskbar with a glass dock.%n%nYou can go back to the usual taskbar whenever you want: click the gear and "Quit Liquid Dock", or uninstall it like any other app.
es.WelcomeLabel2=Liquid Dock sustituye la barra de tareas de Windows por un dock de cristal.%n%nPuedes volver a la barra de siempre cuando quieras: clic en el engranaje y "Salir de Liquid Dock", o desinstálalo como cualquier otra aplicación.
pt.WelcomeLabel2=O Liquid Dock substitui a barra de tarefas do Windows por um dock de vidro.%n%nVocê pode voltar à barra de sempre quando quiser: clique na engrenagem e em "Sair do Liquid Dock", ou desinstale-o como qualquer outro aplicativo.
fr.WelcomeLabel2=Liquid Dock remplace la barre des tâches de Windows par un dock en verre.%n%nVous pouvez revenir à la barre habituelle quand vous voulez : cliquez sur l'engrenage puis sur « Quitter Liquid Dock », ou désinstallez-le comme n'importe quelle application.
de.WelcomeLabel2=Liquid Dock ersetzt die Windows-Taskleiste durch ein Dock aus Glas.%n%nSie können jederzeit zur gewohnten Taskleiste zurückkehren: Klicken Sie auf das Zahnrad und dann auf „Liquid Dock beenden“, oder deinstallieren Sie es wie jede andere App.
it.WelcomeLabel2=Liquid Dock sostituisce la barra delle applicazioni di Windows con un dock di vetro.%n%nPuoi tornare alla barra di sempre quando vuoi: fai clic sull'ingranaggio e su "Esci da Liquid Dock", oppure disinstallalo come qualsiasi altra app.

[CustomMessages]
en.AutoStart=Open Liquid Dock when Windows starts
es.AutoStart=Abrir Liquid Dock al iniciar Windows
pt.AutoStart=Abrir o Liquid Dock ao iniciar o Windows
fr.AutoStart=Ouvrir Liquid Dock au démarrage de Windows
de.AutoStart=Liquid Dock beim Start von Windows öffnen
it.AutoStart=Apri Liquid Dock all'avvio di Windows
en.OpenNow=Open Liquid Dock now
es.OpenNow=Abrir Liquid Dock ahora
pt.OpenNow=Abrir o Liquid Dock agora
fr.OpenNow=Ouvrir Liquid Dock maintenant
de.OpenNow=Liquid Dock jetzt öffnen
it.OpenNow=Apri Liquid Dock adesso
en.Reinstall=Reinstall and keep my settings
es.Reinstall=Reinstalar y conservar mis ajustes
pt.Reinstall=Reinstalar e manter minhas configurações
fr.Reinstall=Réinstaller et conserver mes réglages
de.Reinstall=Neu installieren und meine Einstellungen behalten
it.Reinstall=Reinstalla e mantieni le mie impostazioni
en.ChangeTo=Switch to Liquid Dock %1 and keep my settings
es.ChangeTo=Cambiar a Liquid Dock %1 y conservar mis ajustes
pt.ChangeTo=Mudar para o Liquid Dock %1 e manter minhas configurações
fr.ChangeTo=Passer à Liquid Dock %1 et conserver mes réglages
de.ChangeTo=Zu Liquid Dock %1 wechseln und meine Einstellungen behalten
it.ChangeTo=Passa a Liquid Dock %1 e mantieni le mie impostazioni
en.Already=%1 is already installed
es.Already=%1 ya está instalado
pt.Already=O %1 já está instalado
fr.Already=%1 est déjà installé
de.Already=%1 ist bereits installiert
it.Already=%1 è già installato
en.YouHave=You have version %1.
es.YouHave=Tienes la versión %1.
pt.YouHave=Você tem a versão %1.
fr.YouHave=Vous avez la version %1.
de.YouHave=Sie haben Version %1.
it.YouHave=Hai la versione %1.
en.WhatToDo=What do you want to do?
es.WhatToDo=¿Qué quieres hacer?
pt.WhatToDo=O que você quer fazer?
fr.WhatToDo=Que voulez-vous faire ?
de.WhatToDo=Was möchten Sie tun?
it.WhatToDo=Che cosa vuoi fare?
en.Clean=Reinstall from scratch and delete my settings
es.Clean=Reinstalar de cero y borrar mis ajustes
pt.Clean=Reinstalar do zero e apagar minhas configurações
fr.Clean=Réinstaller à neuf et supprimer mes réglages
de.Clean=Ganz neu installieren und meine Einstellungen löschen
it.Clean=Reinstalla da zero ed elimina le mie impostazioni
en.Remove=Uninstall %1
es.Remove=Desinstalar %1
pt.Remove=Desinstalar o %1
fr.Remove=Désinstaller %1
de.Remove=%1 deinstallieren
it.Remove=Disinstalla %1
en.StillOpen=Liquid Dock is still open. Close it from the gear, "Quit Liquid Dock", and try again.
es.StillOpen=Liquid Dock sigue abierto. Ciérralo desde el engranaje, "Salir de Liquid Dock", y vuelve a intentarlo.
pt.StillOpen=O Liquid Dock ainda está aberto. Feche-o pela engrenagem, "Sair do Liquid Dock", e tente de novo.
fr.StillOpen=Liquid Dock est encore ouvert. Fermez-le depuis l'engrenage, « Quitter Liquid Dock », puis réessayez.
de.StillOpen=Liquid Dock ist noch geöffnet. Schließen Sie es über das Zahnrad, „Liquid Dock beenden“, und versuchen Sie es erneut.
it.StillOpen=Liquid Dock è ancora aperto. Chiudilo dall'ingranaggio, "Esci da Liquid Dock", e riprova.
en.CantRemove=The previous version could not be removed. Uninstall it from Settings, Apps, and try again.
es.CantRemove=No se pudo quitar la versión anterior. Desinstálala desde Configuración, Aplicaciones, y vuelve a intentarlo.
pt.CantRemove=Não foi possível remover a versão anterior. Desinstale-a em Configurações, Aplicativos, e tente de novo.
fr.CantRemove=Impossible de supprimer la version précédente. Désinstallez-la depuis Paramètres, Applications, puis réessayez.
de.CantRemove=Die vorherige Version konnte nicht entfernt werden. Deinstallieren Sie sie unter Einstellungen, Apps, und versuchen Sie es erneut.
it.CantRemove=Impossibile rimuovere la versione precedente. Disinstallala da Impostazioni, App, e riprova.
en.DeleteSettings=Delete your Liquid Dock settings too?
es.DeleteSettings=¿Borrar también tus ajustes de Liquid Dock?
pt.DeleteSettings=Apagar também suas configurações do Liquid Dock?
fr.DeleteSettings=Supprimer aussi vos réglages de Liquid Dock ?
de.DeleteSettings=Auch Ihre Liquid Dock-Einstellungen löschen?
it.DeleteSettings=Eliminare anche le tue impostazioni di Liquid Dock?

[Tasks]
; Al actualizar se respeta lo que el usuario tuviera puesto en Preferencias.
Name: "auto"; Description: "{cm:AutoStart}"; Check: WantsAuto
Name: "auto2"; Description: "{cm:AutoStart}"; Flags: unchecked; Check: not WantsAuto

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "liquid-dock.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Liquid Dock"; Filename: "{app}\liquid-dock.exe"

[Run]
Filename: "{app}\liquid-dock.exe"; Description: "{cm:OpenNow}"; Flags: nowait postinstall

[UninstallDelete]
Type: dirifempty; Name: "{app}"

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{6B0E2C52-6C0B-4E0E-9C1B-5D3F7A9E1B17}_is1';
  KEEP = 0;
  CLEAN = 1;
  REMOVE = 2;

var
  { Desinstalador y versión de lo que ya había; vacíos si no estaba instalado. }
  OldUninstaller, OldVersion, OldName, OldLanguage: String;
  AutoBefore, Leaving, WasOpen, Done: Boolean;
  Choice: TInputOptionWizardPage;

function FindOld: Boolean;
begin
  OldUninstaller := '';
  OldVersion := '';
  OldName := 'Liquid Dock';
  if RegQueryStringValue(HKCU, UninstallKey, 'UninstallString', OldUninstaller) then
    OldUninstaller := RemoveQuotes(OldUninstaller);
  RegQueryStringValue(HKCU, UninstallKey, 'DisplayVersion', OldVersion);
  RegQueryStringValue(HKCU, UninstallKey, 'DisplayName', OldName);
  OldLanguage := '';
  RegQueryStringValue(HKCU, UninstallKey, 'Inno Setup: Language', OldLanguage);
  Result := (OldUninstaller <> '') and FileExists(OldUninstaller);
  if not Result then
    OldUninstaller := '';
end;

function InitializeSetup: Boolean;
begin
  { Se mira ahora porque desinstalar la versión anterior borra el arranque automático. }
  AutoBefore := not FindOld or RegValueExists(HKCU, RunKey, 'LiquidDock') or RegValueExists(HKCU, RunKey, 'Vitral');
  Result := True;
end;

function WantsAuto: Boolean;
begin
  Result := AutoBefore;
end;

procedure InitializeWizard;
var
  First: String;
begin
  if OldUninstaller = '' then
    Exit;
  if OldVersion = '{#SetupSetting("AppVersion")}' then
    First := CustomMessage('Reinstall')
  else
    First := FmtMessage(CustomMessage('ChangeTo'), ['{#SetupSetting("AppVersion")}']);
  Choice := CreateInputOptionPage(wpWelcome, FmtMessage(CustomMessage('Already'), [OldName]),
    FmtMessage(CustomMessage('YouHave'), [OldVersion]), CustomMessage('WhatToDo'), True, False);
  Choice.Add(First);
  Choice.Add(CustomMessage('Clean'));
  Choice.Add(FmtMessage(CustomMessage('Remove'), [OldName]));
  Choice.SelectedValueIndex := KEEP;
end;

function NextButtonClick(Page: Integer): Boolean;
var
  Code: Integer;
begin
  Result := True;
  if (Choice = nil) or (Page <> Choice.ID) or (Choice.SelectedValueIndex <> REMOVE) then
    Exit;
  Result := False;
  WizardForm.Hide;
  Exec(OldUninstaller, '', '', SW_SHOW, ewWaitUntilTerminated, Code);
  if RegKeyExists(HKCU, UninstallKey) then
    { Se arrepintió en la confirmación. }
    WizardForm.Show
  else
  begin
    Leaving := True;
    WizardForm.Close;
  end;
end;

procedure CancelButtonClick(Page: Integer; var Cancel, Confirm: Boolean);
begin
  Confirm := not Leaving;
end;

{ Cierra el dock y espera a que él y su vigilante hayan devuelto la barra de Windows. }
function CloseDock(Exe: String): Boolean;
var
  Code, I: Integer;
begin
  I := 0;
  while CheckForMutexes('LiquidDock') and (I < 50) do
  begin
    if I mod 10 = 0 then
      Exec(Exe, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
    Sleep(200);
    I := I + 1;
  end;
  Result := not CheckForMutexes('LiquidDock');
  if Result then
  begin
    Sleep(700);
    Exec(Exe, '--restore', '', SW_HIDE, ewWaitUntilTerminated, Code);
  end;
end;

{ Quita la versión anterior sin preguntas. El desinstalador silencioso conserva los ajustes. }
function RemoveOld: Boolean;
var
  Code, I: Integer;
begin
  Exec(OldUninstaller, '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART', '', SW_HIDE, ewWaitUntilTerminated, Code);
  I := 0;
  while FileExists(OldUninstaller) and (I < 50) do
  begin
    Sleep(200);
    I := I + 1;
  end;
  Result := not FileExists(OldUninstaller);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  ExtractTemporaryFile('liquid-dock.exe');
  WasOpen := CheckForMutexes('LiquidDock');
  if not CloseDock(ExpandConstant('{tmp}\liquid-dock.exe')) then
  begin
    Result := CustomMessage('StillOpen');
    Exit;
  end;
  if OldUninstaller <> '' then
    if not RemoveOld then
    begin
      Result := CustomMessage('CantRemove');
      Exit;
    end;
  if (Choice <> nil) and (Choice.SelectedValueIndex = CLEAN) then
  begin
    DelTree(ExpandConstant('{userappdata}\LiquidDock'), True, True, True);
    DelTree(ExpandConstant('{userappdata}\Vitral'), True, True, True);
  end;
end;

{ Deja al dock el idioma elegido. Si es el mismo que la otra vez, no pisa el que se haya puesto en el engranaje. }
procedure SaveLanguage;
var
  Text: String;
begin
  { En una actualización silenciosa nadie ha elegido nada, salvo que venga en /LANG. }
  if WizardSilent and (ExpandConstant('{param:LANG|}') = '') then
    Exit;
  Text := ActiveLanguage;
  if Text = OldLanguage then
    Text := Text + ' keep';
  if ForceDirectories(ExpandConstant('{userappdata}\LiquidDock')) then
    SaveStringToFile(ExpandConstant('{userappdata}\LiquidDock\language.txt'), Text, False);
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if Step <> ssPostInstall then
    Exit;
  Done := True;
  SaveLanguage;
  if WizardIsTaskSelected('auto') or WizardIsTaskSelected('auto2') then
    RegWriteStringValue(HKCU, RunKey, 'LiquidDock', '"' + ExpandConstant('{app}\liquid-dock.exe') + '"')
  else
    RegDeleteValue(HKCU, RunKey, 'LiquidDock');
end;

{ Si se cerró el dock para actualizarlo y no se ha podido, vuelve a abrir el que había. }
procedure DeinitializeSetup;
var
  Exe: String;
  Code: Integer;
begin
  if Done or not WasOpen or (OldUninstaller = '') or CheckForMutexes('LiquidDock') then
    Exit;
  Exe := ExtractFilePath(OldUninstaller) + 'liquid-dock.exe';
  if FileExists(Exe) then
    Exec(Exe, '', '', SW_SHOW, ewNoWait, Code);
end;

function InitializeUninstall: Boolean;
begin
  Result := CloseDock(ExpandConstant('{app}\liquid-dock.exe'));
  if not Result then
    SuppressibleMsgBox(CustomMessage('StillOpen'), mbError, MB_OK, IDOK);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step <> usPostUninstall then
    Exit;
  RegDeleteValue(HKCU, RunKey, 'LiquidDock');
  if SuppressibleMsgBox(CustomMessage('DeleteSettings'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
    DelTree(ExpandConstant('{userappdata}\LiquidDock'), True, True, True);
end;
