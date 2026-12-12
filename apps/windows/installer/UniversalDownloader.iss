; Universal Downloader - Windows Per-User Installer (Inno Setup 6)
; Installs unpackaged self-contained WinUI 3 output + managed sidecars into:
;   {localappdata}\Programs\Universal Downloader
; No UAC elevation required (PrivilegesRequired=lowest).

#ifndef MyAppVersion
  #define MyAppVersion "0.1.0"
#endif

#ifndef MyAppArch
  #define MyAppArch "x64"
#endif

#ifndef PublishDir
  #define PublishDir "..\src\UniversalDownloader\bin\Release\net8.0-windows10.0.19041.0\win-x64\publish"
#endif

#define MyAppName "Universal Downloader"
#define MyAppPublisher "Universal Downloader Contributors"
#define MyAppURL "https://github.com/moeMohammad/downloader"
#define MyAppExeName "UniversalDownloader.exe"

[Setup]
AppId={{9B7C5E31-6D0F-4C24-8E7A-2A3581B81D01}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={localappdata}\Programs\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible arm64
ArchitecturesInstallIn64BitMode=x64compatible arm64
MinVersion=10.0.17763
OutputDir=Output
OutputBaseFilename=UniversalDownloader-Setup-{#MyAppArch}-{#MyAppVersion}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
; Self-contained WinUI 3 app, downloader_ffi.dll, Windows App SDK runtime, and bin\ sidecars
Source: "{#PublishDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Clean app-local cache/logs if any were generated inside the install dir; never touch user Downloads.
Type: filesandordirs; Name: "{app}\bin"

[Code]
function IsVCRedistInstalled(): Boolean;
var
  Installed: Cardinal;
begin
  Result := False;
  if RegQueryDWordValue(HKEY_LOCAL_MACHINE, 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64', 'Installed', Installed) then
  begin
    if Installed = 1 then
      Result := True;
  end;
  if (not Result) and RegQueryDWordValue(HKEY_LOCAL_MACHINE, 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\ARM64', 'Installed', Installed) then
  begin
    if Installed = 1 then
      Result := True;
  end;
end;

function InitializeSetup(): Boolean;
var
  MsgResult: Integer;
begin
  Result := True;
  if not IsVCRedistInstalled() then
  begin
    MsgResult := MsgBox(
      'Microsoft Visual C++ 2015-2022 Redistributable was not detected on this system.' + #13#10 + #13#10 +
      'Universal Downloader requires the Visual C++ Runtime to load its native download engine. ' +
      'If the app fails to start after installation, please install the latest Microsoft Visual C++ Redistributable from microsoft.com.' + #13#10 + #13#10 +
      'Continue installing Universal Downloader?',
      mbConfirmation,
      MB_YESNO);
    Result := (MsgResult = IDYES);
  end;
end;
