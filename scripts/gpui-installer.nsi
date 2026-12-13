; Optional Qraft GPUI Windows installer (NSIS 3).
;
; This is a manual/optional packaging path; the supported GPUI release shape is
; still the portable zip/tar.gz. Build with:
;   powershell -File scripts/package-gpui-installer.ps1 -Version 0.3.8
;
; Script arguments:
;   APP_VERSION  version (x.y.z)
;   APP_EXE      absolute path to qraft-gpui.exe
;   OUT_FILE     absolute path to the setup.exe

Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma

!include "MUI2.nsh"
!include "FileFunc.nsh"

!define APP_NAME "Qraft GPUI"
!define APP_PUBLISHER "Qraft"
!define APP_ID "cn.wait.qraft.gpui"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\${APP_NAME}"
InstallDirRegKey HKCU "Software\${APP_ID}" "InstallDir"
ShowInstDetails show
ShowUninstDetails show

VIProductVersion "${APP_VERSION}.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "CompanyName" "${APP_PUBLISHER}"
VIAddVersionKey "FileDescription" "${APP_NAME} installer"
VIAddVersionKey "FileVersion" "${APP_VERSION}"
VIAddVersionKey "ProductVersion" "${APP_VERSION}"

!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\qraft-gpui.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch Qraft GPUI"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "Qraft GPUI" SecMain
  SetOutPath "$INSTDIR"
  File "${APP_EXE}"

  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "Software\${APP_ID}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" \
    "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" \
    "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" \
    "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" \
    "UninstallString" "$INSTDIR\uninstall.exe"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" \
    "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" \
    "NoRepair" 1

  CreateDirectory "$SMPROGRAMS\Qraft GPUI"
  CreateShortCut "$SMPROGRAMS\Qraft GPUI\Qraft GPUI.lnk" "$INSTDIR\qraft-gpui.exe"
  CreateShortCut "$SMPROGRAMS\Qraft GPUI\Uninstall Qraft GPUI.lnk" "$INSTDIR\uninstall.exe"
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\qraft-gpui.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Qraft GPUI\Qraft GPUI.lnk"
  Delete "$SMPROGRAMS\Qraft GPUI\Uninstall Qraft GPUI.lnk"
  RMDir "$SMPROGRAMS\Qraft GPUI"
  DeleteRegKey HKCU "Software\${APP_ID}"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}"
SectionEnd
