; Per-user installer; source windows must be restored by normal app exit first.
Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!ifndef VERSION
!error "VERSION is required"
!endif
!ifndef PAYLOAD
!error "PAYLOAD is required"
!endif
!ifndef OUTPUT
!error "OUTPUT is required"
!endif
Name "Stage Manager"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\StageManager"
InstallDirRegKey HKCU "Software\StageManagerPrototype" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Stage Manager"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 Stage Manager prototype contributors"
VIAddVersionKey "FileDescription" "Stage Manager per-user installer"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\stage-manager-prototype.exe"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
Function CheckRunning
  System::Call 'kernel32::OpenMutexW(i 0x100000, i 0, w "Local\StageManagerPrototype.Instance") p.r0'
  ${If} $0 != 0
    System::Call 'kernel32::CloseHandle(p r0)'
    MessageBox MB_OK|MB_ICONEXCLAMATION "Exit Stage Manager normally before installing. This restores managed windows and stops its recovery guard."
    Abort
  ${EndIf}
FunctionEnd
Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "This release requires 64-bit Windows."
    Abort
  ${EndIf}
  SetRegView 64
  Call CheckRunning
FunctionEnd
Section "Stage Manager"
  Call CheckRunning
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File /oname=stage-manager-prototype.exe "${PAYLOAD}"
  File /oname=LICENSE "..\LICENSE"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateDirectory "$SMPROGRAMS\Stage Manager"
  CreateShortcut "$SMPROGRAMS\Stage Manager\Stage Manager.lnk" "$INSTDIR\stage-manager-prototype.exe"
  CreateShortcut "$SMPROGRAMS\Stage Manager\Uninstall.lnk" "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\StageManagerPrototype" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\StageManagerPrototype" "DisplayName" "Stage Manager"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\StageManagerPrototype" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\StageManagerPrototype" "DisplayIcon" "$INSTDIR\stage-manager-prototype.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\StageManagerPrototype" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\StageManagerPrototype" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\StageManagerPrototype" "NoRepair" 1
SectionEnd
Function un.onInit
  SetRegView 64
  System::Call 'kernel32::OpenMutexW(i 0x100000, i 0, w "Local\StageManagerPrototype.Instance") p.r0'
  ${If} $0 != 0
    System::Call 'kernel32::CloseHandle(p r0)'
    MessageBox MB_OK|MB_ICONEXCLAMATION "Exit Stage Manager normally before uninstalling."
    Abort
  ${EndIf}
FunctionEnd
Section "Uninstall"
  SetShellVarContext current
  Delete "$INSTDIR\stage-manager-prototype.exe"
  Delete "$INSTDIR\stage-manager-prototype.exe.previous"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Stage Manager\Stage Manager.lnk"
  Delete "$SMPROGRAMS\Stage Manager\Uninstall.lnk"
  RMDir "$SMPROGRAMS\Stage Manager"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\StageManagerPrototype"
  DeleteRegKey HKCU "Software\StageManagerPrototype"
  ; Preferences/groups/recovery data remain in LOCALAPPDATA\StageManagerPrototype.
SectionEnd
