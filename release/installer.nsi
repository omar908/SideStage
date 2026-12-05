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
Name "SideStage"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\SideStage"
InstallDirRegKey HKCU "Software\StageManagerPrototype" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "SideStage"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 Stage Manager prototype contributors"
VIAddVersionKey "FileDescription" "SideStage per-user installer"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
!define MUI_ICON "..\assets\branding\SideStage.ico"
!define MUI_UNICON "..\assets\branding\SideStage.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\SideStage.exe"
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
  ${If} ${Errors}
  ${OrIf} $0 != 0
    System::Call 'kernel32::CloseHandle(p r0)'
    MessageBox MB_OK|MB_ICONEXCLAMATION "Exit SideStage normally before installing. This restores managed windows and stops its recovery guard."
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
Section "SideStage"
  Call CheckRunning
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File /oname=SideStage.exe "${PAYLOAD}"
  File /oname=LICENSE "..\LICENSE"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateDirectory "$SMPROGRAMS\SideStage"
  CreateShortcut "$SMPROGRAMS\SideStage\SideStage.lnk" "$INSTDIR\SideStage.exe"
  CreateShortcut "$SMPROGRAMS\SideStage\Uninstall.lnk" "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\StageManagerPrototype" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\StageManagerPrototype" "DisplayName" "SideStage"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\StageManagerPrototype" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\StageManagerPrototype" "DisplayIcon" "$INSTDIR\SideStage.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\StageManagerPrototype" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\StageManagerPrototype" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\StageManagerPrototype" "NoRepair" 1
  ; Refresh the executable path without resetting the user's Windows startup choice.
  ClearErrors
  ExecWait '"$INSTDIR\SideStage.exe" --register-startup' $0
  ${If} $0 != 0
    MessageBox MB_OK|MB_ICONEXCLAMATION "Startup registration could not be saved. You can retry in Settings."
  ${EndIf}
  Delete "$INSTDIR\stage-manager-prototype.exe"
  Delete "$INSTDIR\stage-manager-prototype.exe.previous"
  Delete "$SMPROGRAMS\Stage Manager\Stage Manager.lnk"
  Delete "$SMPROGRAMS\Stage Manager\Uninstall.lnk"
  RMDir "$SMPROGRAMS\Stage Manager"
SectionEnd
Function un.onInit
  SetRegView 64
  System::Call 'kernel32::OpenMutexW(i 0x100000, i 0, w "Local\StageManagerPrototype.Instance") p.r0'
  ${If} $0 != 0
    System::Call 'kernel32::CloseHandle(p r0)'
    MessageBox MB_OK|MB_ICONEXCLAMATION "Exit SideStage normally before uninstalling."
    Abort
  ${EndIf}
FunctionEnd
Section "Uninstall"
  SetShellVarContext current
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "SideStage"
  StrCmp $0 '"$INSTDIR\SideStage.exe" --startup' 0 startup_done
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "SideStage"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "SideStage"
  startup_done:
  Delete "$INSTDIR\stage-manager-prototype.exe"
  Delete "$INSTDIR\stage-manager-prototype.exe.previous"
  Delete "$INSTDIR\SideStage.exe"
  Delete "$INSTDIR\SideStage.exe.previous"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\SideStage\SideStage.lnk"
  Delete "$SMPROGRAMS\SideStage\Uninstall.lnk"
  RMDir "$SMPROGRAMS\SideStage"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\StageManagerPrototype"
  DeleteRegKey HKCU "Software\StageManagerPrototype"
  ; Preferences/groups/recovery data remain in LOCALAPPDATA\StageManagerPrototype.
SectionEnd
