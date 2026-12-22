; Instalador de Vitral (Inno Setup 6). Se instala solo para el usuario, sin permisos de administrador.
; ISCC.exe /DExe=ruta\a\vitral.exe instalador\vitral.iss
#ifndef Exe
  #define Exe "..\target\release\vitral.exe"
#endif
#define Version GetVersionNumbersString(Exe)

[Setup]
AppId={{6B0E2C52-6C0B-4E0E-9C1B-5D3F7A9E1B17}
AppName=Vitral
AppVersion={#Copy(Version, 1, RPos(".", Version) - 1)}
AppPublisher=CarlosAlvarez96
AppPublisherURL=https://github.com/CarlosAlvarez96/vitral
DefaultDirName={autopf}\Vitral
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=no
PrivilegesRequired=lowest
MinVersion=10.0.22000
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\assets\vitral.ico
UninstallDisplayIcon={app}\vitral.exe
UninstallDisplayName=Vitral
WizardStyle=modern
CloseApplications=no
UsePreviousTasks=no
Compression=lzma2/max
SolidCompression=yes
OutputDir=..\dist
OutputBaseFilename=Instalar-Vitral

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Messages]
es.WelcomeLabel2=Vitral sustituye la barra de tareas de Windows por un dock de cristal.%n%nPuedes volver a la barra de siempre cuando quieras: clic en el engranaje y "Salir de Vitral", o desinstálalo como cualquier otra aplicación.

[Tasks]
; Al actualizar se respeta lo que el usuario tuviera puesto en Preferencias.
Name: "auto"; Description: "Abrir Vitral al iniciar Windows"; Check: WantsAuto
Name: "auto2"; Description: "Abrir Vitral al iniciar Windows"; Flags: unchecked; Check: not WantsAuto

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "vitral.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Vitral"; Filename: "{app}\vitral.exe"

[Run]
Filename: "{app}\vitral.exe"; Description: "Abrir Vitral ahora"; Flags: nowait postinstall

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
  OldUninstaller, OldVersion: String;
  AutoBefore, Leaving: Boolean;
  Choice: TInputOptionWizardPage;

function FindOld: Boolean;
begin
  OldUninstaller := '';
  OldVersion := '';
  if RegQueryStringValue(HKCU, UninstallKey, 'UninstallString', OldUninstaller) then
    OldUninstaller := RemoveQuotes(OldUninstaller);
  RegQueryStringValue(HKCU, UninstallKey, 'DisplayVersion', OldVersion);
  Result := (OldUninstaller <> '') and FileExists(OldUninstaller);
  if not Result then
    OldUninstaller := '';
end;

function InitializeSetup: Boolean;
begin
  { Se mira ahora porque desinstalar la versión anterior borra el arranque automático. }
  AutoBefore := not FileExists(ExpandConstant('{autopf}\Vitral\vitral.exe')) or RegValueExists(HKCU, RunKey, 'Vitral');
  FindOld;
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
    First := 'Reinstalar y conservar mis ajustes'
  else
    First := 'Cambiar a la versión {#SetupSetting("AppVersion")} y conservar mis ajustes';
  Choice := CreateInputOptionPage(wpWelcome, 'Vitral ya está instalado',
    'Tienes la versión ' + OldVersion + '.', '¿Qué quieres hacer?', True, False);
  Choice.Add(First);
  Choice.Add('Reinstalar de cero y borrar mis ajustes');
  Choice.Add('Desinstalar Vitral');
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
  while CheckForMutexes('VitralDock') and (I < 50) do
  begin
    if I mod 10 = 0 then
      Exec(Exe, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
    Sleep(200);
    I := I + 1;
  end;
  Result := not CheckForMutexes('VitralDock');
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
  ExtractTemporaryFile('vitral.exe');
  if not CloseDock(ExpandConstant('{tmp}\vitral.exe')) then
  begin
    Result := 'Vitral sigue abierto. Ciérralo desde el engranaje, "Salir de Vitral", y vuelve a intentarlo.';
    Exit;
  end;
  if OldUninstaller <> '' then
    if not RemoveOld then
    begin
      Result := 'No se pudo quitar la versión anterior. Desinstálala desde Configuración, Aplicaciones, y vuelve a intentarlo.';
      Exit;
    end;
  if (Choice <> nil) and (Choice.SelectedValueIndex = CLEAN) then
    DelTree(ExpandConstant('{userappdata}\Vitral'), True, True, True);
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if Step <> ssPostInstall then
    Exit;
  if WizardIsTaskSelected('auto') or WizardIsTaskSelected('auto2') then
    RegWriteStringValue(HKCU, RunKey, 'Vitral', '"' + ExpandConstant('{app}\vitral.exe') + '"')
  else
    RegDeleteValue(HKCU, RunKey, 'Vitral');
end;

function InitializeUninstall: Boolean;
begin
  Result := CloseDock(ExpandConstant('{app}\vitral.exe'));
  if not Result then
    SuppressibleMsgBox('Vitral sigue abierto. Ciérralo desde el engranaje y vuelve a intentarlo.', mbError, MB_OK, IDOK);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step <> usPostUninstall then
    Exit;
  RegDeleteValue(HKCU, RunKey, 'Vitral');
  if SuppressibleMsgBox('¿Borrar también tus ajustes de Vitral?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
    DelTree(ExpandConstant('{userappdata}\Vitral'), True, True, True);
end;
