; Installeur Windows de RendLargent (Inno Setup 6).
; Construit par .github/workflows :
;   ISCC.exe /DAppVersion=0.0.1 /DNumVersion=0.0.1.0 packaging\windows\rendlargent.iss
; Installation par utilisateur (pas de droits administrateur) : les mises à jour
; se font en un clic, sans fenêtre de contrôle de compte.
; Attendu dans target\webview2 : MicrosoftEdgeWebview2Setup.exe (installeur
; officiel de Microsoft, utilisé seulement si WebView2 manque : vieux Windows 10).

#ifndef AppVersion
  #define AppVersion "0.0.0-dev"
#endif
#ifndef NumVersion
  #define NumVersion "0.0.0.0"
#endif
#define Identifier "io.github.nayxyann.rendlargent"

[Setup]
AppId={{B7A4D0C6-52E1-4F0B-8E37-9C1D6A2F7E54}
AppName=RendLargent
AppVersion={#AppVersion}
AppVerName=RendLargent {#AppVersion}
AppPublisher=NayxYann
AppPublisherURL=https://github.com/NayxYann/RendLargent
AppSupportURL=https://github.com/NayxYann/RendLargent/issues
AppUpdatesURL=https://github.com/NayxYann/RendLargent/releases
VersionInfoVersion={#NumVersion}
DefaultDirName={autopf}\RendLargent
DefaultGroupName=RendLargent
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\..\dist
OutputBaseFilename=RendLargent-{#AppVersion}-windows-setup
SetupIconFile=..\..\crates\rendlargent\icons\icon.ico
UninstallDisplayIcon={app}\rendlargent.exe
UninstallDisplayName=RendLargent
LicenseFile=..\..\LICENSE
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=force
RestartApplications=no
ShowLanguageDialog=no

[Languages]
Name: "french"; MessagesFile: "compiler:Languages\French.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\..\target\release\rendlargent.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\..\target\webview2\MicrosoftEdgeWebview2Setup.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall; Check: NeedsWebView2

[Icons]
Name: "{autoprograms}\RendLargent"; Filename: "{app}\rendlargent.exe"
; Icône du bureau : la case de l'installeur décide. Mise à jour silencieuse :
; recréée seulement si elle est encore là ; supprimée à la main, elle ne
; revient pas.
Name: "{autodesktop}\RendLargent"; Filename: "{app}\rendlargent.exe"; Tasks: desktopicon; Check: DesktopIconWanted

[Run]
Filename: "{tmp}\MicrosoftEdgeWebview2Setup.exe"; Parameters: "/silent /install"; StatusMsg: "Installation du composant d'affichage de Microsoft (WebView2)..."; Check: NeedsWebView2
; Pas de « skipifsilent » : après une mise à jour silencieuse, RendLargent redémarre tout seul.
Filename: "{app}\rendlargent.exe"; Description: "{cm:LaunchProgram,RendLargent}"; Flags: nowait postinstall

[UninstallDelete]
; Cache d'affichage de la fenêtre : aucune donnée du budget n'y est.
Type: filesandordirs; Name: "{localappdata}\{#Identifier}"

[Code]
const
  WebView2Key = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';

function HasVersion(Root: Integer; Key: String): Boolean;
var
  V: String;
begin
  Result := RegQueryStringValue(Root, Key, 'pv', V) and (V <> '') and (V <> '0.0.0.0');
end;

function NeedsWebView2(): Boolean;
begin
  Result := not (HasVersion(HKLM, 'SOFTWARE\WOW6432Node\' + WebView2Key)
    or HasVersion(HKLM, 'SOFTWARE\' + WebView2Key)
    or HasVersion(HKCU, 'Software\' + WebView2Key));
end;

function DesktopIconWanted(): Boolean;
begin
  Result := (not WizardSilent()) or FileExists(ExpandConstant('{autodesktop}\RendLargent.lnk'));
end;

// L'application se ferme juste après avoir lancé une mise à jour ou la
// désinstallation : on lui laisse le temps de finir sa sauvegarde.
procedure WaitForExit();
var
  I: Integer;
begin
  for I := 1 to 60 do
  begin
    if not CheckForMutexes('{#Identifier}-sim') then
      Exit;
    Sleep(250);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  if WizardSilent() then
    WaitForExit();
  Result := '';
end;

function InitializeUninstall(): Boolean;
begin
  WaitForExit();
  Result := not CheckForMutexes('{#Identifier}-sim');
  if not Result then
    SuppressibleMsgBox('Fermez RendLargent, puis relancez la désinstallation.', mbError, MB_OK, IDOK);
end;

// Désinstallation « tout supprimer » lancée depuis RendLargent : un fichier
// repère est posé dans le dossier des données ; on supprime alors ce dossier à
// la fin. Sans repère (désinstallation depuis Windows, ou « garder mes
// données »), le budget reste. Même nom que PURGE_MARKER (src/uninstall.rs).
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Data: String;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    Data := ExpandConstant('{userappdata}\RendLargent');
    if FileExists(Data + '\desinstallation-complete') then
      DelTree(Data, True, True, True);
  end;
end;
