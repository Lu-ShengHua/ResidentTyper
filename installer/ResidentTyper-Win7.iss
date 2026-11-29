#define MyAppName "神外小助手"
#define MyAppVersion "1.5.6"
#define MyAppPublisher "ResidentTyper"
#define MyAppExeName "resident_typer_demo.exe"

[Setup]
AppId={{9C548CE6-6455-4A27-A5D8-C368DCC38D2C}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\Programs\ResidentTyper
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
OutputDir=..\release
#ifdef BuildWin10
OutputBaseFilename=ResidentTyper-v{#MyAppVersion}-Windows10-x64-Setup
#else
OutputBaseFilename=ResidentTyper-v{#MyAppVersion}-Windows7-x64-Setup
#endif
SetupIconFile=..\assets\app_logo.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#ifdef BuildWin10
MinVersion=10.0
#else
MinVersion=6.1sp1
#endif
PrivilegesRequired=lowest
CloseApplications=yes
RestartApplications=no
VersionInfoVersion={#MyAppVersion}.0
VersionInfoProductName={#MyAppName}
VersionInfoProductVersion={#MyAppVersion}

[Languages]
Name: "chinesesimplified"; MessagesFile: ".\ChineseSimplified.isl"

[Files]
#ifdef BuildWin10
Source: "..\target_v156_msvc\release\resident_typer_demo.exe"; DestDir: "{app}"; Flags: ignoreversion
#else
Source: "..\target_win7_msvc\x86_64-pc-windows-msvc\release\resident_typer_demo.exe"; DestDir: "{app}"; Flags: ignoreversion
#endif
Source: "..\可修改文本\*"; DestDir: "{app}\可修改文本"; Flags: onlyifdoesntexist recursesubdirs createallsubdirs uninsneveruninstall
Source: "..\scripts\*"; DestDir: "{app}\scripts"; Flags: onlyifdoesntexist recursesubdirs createallsubdirs uninsneveruninstall
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\版本更新记录.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: ".\ChineseSimplified.LICENSE.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "附加快捷方式："; Flags: unchecked

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "运行{#MyAppName}"; Flags: nowait postinstall skipifsilent
