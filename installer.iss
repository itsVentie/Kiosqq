[Setup]
AppName=Kiosqq
AppVersion=0.1.0
AppPublisher=itsVentie
DefaultDirName={autopf}\Kiosqq
DefaultGroupName=Kiosqq
OutputDir=dist
OutputBaseFilename=Kiosqq-Setup-0.1.0
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest

[Files]
Source: "C:\cargo_targets\release\kiosqq.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "README.md"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "theme.json"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "release-v0.1.0\SHA256SUMS.txt"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist

[Icons]
Name: "{group}\Kiosqq"; Filename: "{app}\kiosqq.exe"
Name: "{autodesktop}\Kiosqq"; Filename: "{app}\kiosqq.exe"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop icon"; GroupDescription: "Additional icons:"; Flags: unchecked

[Run]
Filename: "{app}\kiosqq.exe"; Description: "Launch Kiosqq"; Flags: nowait postinstall skipifsilent