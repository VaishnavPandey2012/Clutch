; Compile with NSIS 3.10+ from the repository root. Pass absolute paths
; with -DAPP_EXE=... and -DSETUP_EXE=... to override the Cargo defaults.
Unicode true
ManifestSupportedOS all
ManifestDPIAware true
RequestExecutionLevel user
SetCompressor /SOLID lzma
AllowSkipFiles off

!include "MUI2.nsh"
!include "WinVer.nsh"
!include "x64.nsh"
!include "Sections.nsh"

!define VERSION "0.1.0"
!define REGKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Clutch"
!ifndef APP_EXE
  !ifdef NSIS_WIN32_MAKENSIS
    !define APP_EXE "..\..\target\release\clutch.exe"
  !else
    !define APP_EXE "../../target/x86_64-pc-windows-gnullvm/release/clutch.exe"
  !endif
!endif
!define /ifndef SETUP_EXE "..\..\target\Clutch-${VERSION}-x64-Setup.exe"

Name "Clutch"
OutFile "${SETUP_EXE}"
InstallDir "$LOCALAPPDATA\Programs\Clutch"
BrandingText "Clutch  /  ${VERSION}  /  x64"

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1033 "ProductName" "Clutch"
VIAddVersionKey /LANG=1033 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "FileDescription" "Clutch Setup"
VIAddVersionKey /LANG=1033 "FileVersion" "${VERSION}.0"
VIAddVersionKey /LANG=1033 "CompanyName" "Vaishnav Pandey"
VIAddVersionKey /LANG=1033 "LegalCopyright" "Copyright 2026 Vaishnav Pandey"

!define MUI_ICON "..\..\assets\clutch.ico"
!define MUI_UNICON "..\..\assets\clutch.ico"
!define MUI_ABORTWARNING
!define MUI_PAGE_HEADER_TEXT "Clutch  /  Lock In. Play Better."
!define MUI_PAGE_HEADER_SUBTEXT "Choose your shortcuts. Clutch will install for your Windows account only."
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\clutch.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open Clutch"
!insertmacro MUI_PAGE_FINISH

!define MUI_UNCONFIRMPAGE_TEXT_TOP "Clutch and its shortcuts will be removed. Your settings and session history will stay on this PC."
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "Clutch" App
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "/oname=clutch.exe" "${APP_EXE}"
  File "/oname=LICENSE.txt" "..\..\LICENSE"
  File "/oname=ThirdParty.txt" "..\..\target\ThirdParty.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "${REGKEY}" "DisplayName" "Clutch"
  WriteRegStr HKCU "${REGKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${REGKEY}" "Publisher" "Vaishnav Pandey"
  WriteRegStr HKCU "${REGKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${REGKEY}" "DisplayIcon" '"$INSTDIR\clutch.exe",0'
  WriteRegStr HKCU "${REGKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${REGKEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${REGKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${REGKEY}" "NoRepair" 1
  SectionGetSize ${App} $0
  WriteRegDWORD HKCU "${REGKEY}" "EstimatedSize" $0
SectionEnd

Section "Start menu shortcut" StartMenu
  CreateShortcut "$SMPROGRAMS\Clutch.lnk" "$INSTDIR\clutch.exe"
  WriteRegDWORD HKCU "${REGKEY}" "StartMenu" 1
SectionEnd

Section /o "Desktop shortcut" Desktop
  CreateShortcut "$DESKTOP\Clutch.lnk" "$INSTDIR\clutch.exe"
  WriteRegDWORD HKCU "${REGKEY}" "Desktop" 1
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${App} "Install Clutch in $INSTDIR. Close any running copy before upgrading."
  !insertmacro MUI_DESCRIPTION_TEXT ${StartMenu} "Open Clutch from the Windows Start menu."
  !insertmacro MUI_DESCRIPTION_TEXT ${Desktop} "Place a Clutch shortcut on this desktop."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

; Only manage shortcuts previously created by this installer.
!macro RemoveLink Key Folder
  ReadRegDWORD $0 HKCU "${REGKEY}" "${Key}"
  ${If} $0 == 1
    Delete "${Folder}\Clutch.lnk"
  ${EndIf}
  WriteRegDWORD HKCU "${REGKEY}" "${Key}" 0
!macroend

; Preserve choices during upgrades. Never overwrite a pre-existing shortcut
; that was not created by Clutch.
!macro InitLink Key Folder Id
  ReadRegDWORD $0 HKCU "${REGKEY}" "${Key}"
  ${If} $0 == 1
    !insertmacro SelectSection ${Id}
  ${ElseIf} ${FileExists} "${Folder}\Clutch.lnk"
    SectionSetFlags ${Id} ${SF_RO}
  ${ElseIf} $0 == 0
    !insertmacro UnselectSection ${Id}
  ${EndIf}
!macroend

Section -Finish
  ${IfNot} ${SectionIsSelected} ${StartMenu}
    !insertmacro RemoveLink StartMenu "$SMPROGRAMS"
  ${EndIf}
  ${IfNot} ${SectionIsSelected} ${Desktop}
    !insertmacro RemoveLink Desktop "$DESKTOP"
  ${EndIf}
SectionEnd

Function .onInit
  SetShellVarContext current
  ${IfNot} ${AtLeastWin10}
  ${OrIfNot} ${IsNativeAMD64}
    MessageBox MB_OK|MB_ICONSTOP "Clutch requires Windows 10 or later on an x64 PC." /SD IDOK
    SetErrorLevel 1
    Abort
  ${EndIf}
  ReadRegStr $0 HKCU "${REGKEY}" "InstallLocation"
  ${If} $0 != "$INSTDIR"
    ${If} ${FileExists} "$INSTDIR\clutch.exe"
    ${OrIf} ${FileExists} "$INSTDIR\Uninstall.exe"
    ${OrIf} ${FileExists} "$INSTDIR\LICENSE.txt"
    ${OrIf} ${FileExists} "$INSTDIR\ThirdParty.txt"
      MessageBox MB_OK|MB_ICONSTOP "Another installation already uses $INSTDIR. Move those files before installing Clutch." /SD IDOK
      SetErrorLevel 1
      Abort
    ${EndIf}
  ${EndIf}
  !insertmacro InitLink StartMenu "$SMPROGRAMS" ${StartMenu}
  !insertmacro InitLink Desktop "$DESKTOP" ${Desktop}
FunctionEnd

Section "Uninstall"
  SetShellVarContext current
  ReadRegStr $0 HKCU "${REGKEY}" "InstallLocation"
  ${If} $0 != "$INSTDIR"
    MessageBox MB_OK|MB_ICONSTOP "Run the uninstaller from your Clutch installation folder." /SD IDOK
    SetErrorLevel 1
    Abort
  ${EndIf}
  retry:
    ClearErrors
    Delete "$INSTDIR\clutch.exe"
    ${If} ${Errors}
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Close Clutch, then choose Retry." /SD IDCANCEL IDRETRY retry
      SetErrorLevel 1
      Abort
    ${EndIf}
  !insertmacro RemoveLink StartMenu "$SMPROGRAMS"
  !insertmacro RemoveLink Desktop "$DESKTOP"
  DeleteRegKey HKCU "${REGKEY}"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\ThirdParty.txt"
  Delete "$INSTDIR\Uninstall.exe"
  ; Leave unrelated files and all user data intact.
  RMDir "$INSTDIR"
SectionEnd
