#define Name "Cineo"
#define Exe "cineo.exe"
#define Url "https://github.com/mdmrk/cineo"

[Setup]
AppId={{9D0B2A54-6C1E-4E0B-9B57-3F2C8A71D6E4}
AppName={#Name}
AppVersion={#Version}
AppPublisher=mdmrk
AppPublisherURL={#Url}
AppSupportURL={#Url}/issues
AppUpdatesURL={#Url}/releases
UninstallDisplayName={#Name}
UninstallDisplayIcon={app}\{#Exe}
VersionInfoVersion={#Version}
DefaultDirName={localappdata}\Programs\{#Name}
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
MinVersion=10.0
CloseApplications=yes
RestartApplications=no
SetupIconFile={#Root}\crates\cineo-desktop\assets\brand\icon.ico
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputDir={#Output}
OutputBaseFilename=cineo-x86_64-windows-setup

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "pt"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "it"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "ja"; MessagesFile: "compiler:Languages\Japanese.isl"

[InstallDelete]
Type: filesandordirs; Name: "{app}\licenses"

[Files]
Source: "{#Input}\{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Input}\cineo-licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\{#Name}"; Filename: "{app}\{#Exe}"; WorkingDir: "{app}"; Comment: "Cineo media center"

[Run]
Filename: "{app}\{#Exe}"; Description: "{cm:LaunchProgram,{#Name}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\{#Exe}.old"
Type: filesandordirs; Name: "{app}\licenses"
