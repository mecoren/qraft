; Qraft Rune Windows installer (NSIS 3).
;
; The same Windows install shape as Tauri / GPUI; the portable zip stays.
; Build with:
;   powershell -File scripts/package-installer.ps1 -Version 0.3.8
;
; Script arguments:
;   APP_VERSION  version (x.y.z)
;   APP_EXE      absolute path to qraft-rune.exe
;   APP_ICON     absolute path to icon.ico
;   OUT_FILE     absolute path to the setup.exe
;
; Writes HKCU only: ProgID / Applications / OpenWithProgids and the uninstall
; entry belong to the current user; the default association and HKLM are never
; touched. The extension list must match bundle.fileAssociations in
; tauri.conf.json and the EXTENSIONS list in src/file_assoc.rs;
; scripts/check-rune-installer.mjs rejects drift. Keep this file ASCII-only:
; makensis reads non-BOM scripts as ANSI.

Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
; NSIS defaults to an 8 MB LZMA dictionary; 64 MB cuts the installer by ~0.8 MB
; (128 MB exceeds 32-bit makensis' deflateInit limit). Unpacking needs ~64 MB RAM.
SetCompressorDictSize 64

!include "MUI2.nsh"
!include "FileFunc.nsh"

!define APP_NAME "Qraft Rune"
!define APP_PUBLISHER "Qraft"
!define APP_ID "cn.wait.qraft.rune"
!define APP_EXE_NAME "qraft-rune.exe"
!define APP_PROGID "Qraft.Rune"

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
VIAddVersionKey "LegalCopyright" "Copyright (c) Qraft"

!ifdef APP_ICON
  Icon "${APP_ICON}"
  UninstallIcon "${APP_ICON}"
  !define MUI_ICON "${APP_ICON}"
  !define MUI_UNICON "${APP_ICON}"
!endif

!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\qraft-rune.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch Qraft Rune"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

; Register "Open with" only; never claim the default program.
!macro RegisterExtension EXT
  WriteRegStr HKCU "Software\Classes\.${EXT}\OpenWithProgids" "${APP_PROGID}" ""
  WriteRegStr HKCU "Software\Classes\Applications\${APP_EXE_NAME}\SupportedTypes" ".${EXT}" ""
!macroend

!macro UnregisterExtension EXT
  DeleteRegValue HKCU "Software\Classes\.${EXT}\OpenWithProgids" "${APP_PROGID}"
!macroend

Section "Qraft Rune" SecMain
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
    "DisplayIcon" "$INSTDIR\${APP_EXE_NAME},0"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" \
    "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" \
    "UninstallString" "$INSTDIR\uninstall.exe"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" \
    "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" \
    "NoRepair" 1

  CreateDirectory "$SMPROGRAMS\Qraft Rune"
  CreateShortCut "$SMPROGRAMS\Qraft Rune\Qraft Rune.lnk" "$INSTDIR\qraft-rune.exe"
  CreateShortCut "$SMPROGRAMS\Qraft Rune\Uninstall Qraft Rune.lnk" "$INSTDIR\uninstall.exe"

  ; Same OpenWith identity as the portable manual registration (file_assoc.rs);
  ; no default association.
  WriteRegStr HKCU "Software\Classes\${APP_PROGID}" "" "Qraft document"
  WriteRegStr HKCU "Software\Classes\${APP_PROGID}\DefaultIcon" "" \
    "$INSTDIR\${APP_EXE_NAME},0"
  WriteRegStr HKCU "Software\Classes\${APP_PROGID}\shell\open\command" "" \
    '"$INSTDIR\${APP_EXE_NAME}" "%1"'
  WriteRegStr HKCU "Software\Classes\Applications\${APP_EXE_NAME}\shell\open\command" "" \
    '"$INSTDIR\${APP_EXE_NAME}" "%1"'
  WriteRegStr HKCU "Software\Classes\Applications\${APP_EXE_NAME}\DefaultIcon" "" \
    "$INSTDIR\${APP_EXE_NAME},0"

  !insertmacro RegisterExtension txt
  !insertmacro RegisterExtension json
  !insertmacro RegisterExtension md
  !insertmacro RegisterExtension markdown
  !insertmacro RegisterExtension csv
  !insertmacro RegisterExtension pdf
  !insertmacro RegisterExtension docx
  !insertmacro RegisterExtension docm
  !insertmacro RegisterExtension doc
  !insertmacro RegisterExtension xlsx
  !insertmacro RegisterExtension xlsm
  !insertmacro RegisterExtension xls
  !insertmacro RegisterExtension pptx
  !insertmacro RegisterExtension pptm
  !insertmacro RegisterExtension ppt
  !insertmacro RegisterExtension log
  !insertmacro RegisterExtension xml
  !insertmacro RegisterExtension yaml
  !insertmacro RegisterExtension yml
  !insertmacro RegisterExtension toml
  !insertmacro RegisterExtension ini
  !insertmacro RegisterExtension conf
  !insertmacro RegisterExtension env
  !insertmacro RegisterExtension js
  !insertmacro RegisterExtension ts
  !insertmacro RegisterExtension jsx
  !insertmacro RegisterExtension tsx
  !insertmacro RegisterExtension py
  !insertmacro RegisterExtension rs
  !insertmacro RegisterExtension go
  !insertmacro RegisterExtension java
  !insertmacro RegisterExtension c
  !insertmacro RegisterExtension h
  !insertmacro RegisterExtension cpp
  !insertmacro RegisterExtension hpp
  !insertmacro RegisterExtension sh
  !insertmacro RegisterExtension bash
  !insertmacro RegisterExtension sql
  !insertmacro RegisterExtension vue
  !insertmacro RegisterExtension svelte
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\qraft-rune.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Qraft Rune\Qraft Rune.lnk"
  Delete "$SMPROGRAMS\Qraft Rune\Uninstall Qraft Rune.lnk"
  RMDir "$SMPROGRAMS\Qraft Rune"

  !insertmacro UnregisterExtension txt
  !insertmacro UnregisterExtension json
  !insertmacro UnregisterExtension md
  !insertmacro UnregisterExtension markdown
  !insertmacro UnregisterExtension csv
  !insertmacro UnregisterExtension pdf
  !insertmacro UnregisterExtension docx
  !insertmacro UnregisterExtension docm
  !insertmacro UnregisterExtension doc
  !insertmacro UnregisterExtension xlsx
  !insertmacro UnregisterExtension xlsm
  !insertmacro UnregisterExtension xls
  !insertmacro UnregisterExtension pptx
  !insertmacro UnregisterExtension pptm
  !insertmacro UnregisterExtension ppt
  !insertmacro UnregisterExtension log
  !insertmacro UnregisterExtension xml
  !insertmacro UnregisterExtension yaml
  !insertmacro UnregisterExtension yml
  !insertmacro UnregisterExtension toml
  !insertmacro UnregisterExtension ini
  !insertmacro UnregisterExtension conf
  !insertmacro UnregisterExtension env
  !insertmacro UnregisterExtension js
  !insertmacro UnregisterExtension ts
  !insertmacro UnregisterExtension jsx
  !insertmacro UnregisterExtension tsx
  !insertmacro UnregisterExtension py
  !insertmacro UnregisterExtension rs
  !insertmacro UnregisterExtension go
  !insertmacro UnregisterExtension java
  !insertmacro UnregisterExtension c
  !insertmacro UnregisterExtension h
  !insertmacro UnregisterExtension cpp
  !insertmacro UnregisterExtension hpp
  !insertmacro UnregisterExtension sh
  !insertmacro UnregisterExtension bash
  !insertmacro UnregisterExtension sql
  !insertmacro UnregisterExtension vue
  !insertmacro UnregisterExtension svelte

  DeleteRegKey HKCU "Software\Classes\Applications\${APP_EXE_NAME}"
  DeleteRegKey HKCU "Software\Classes\${APP_PROGID}"
  DeleteRegKey HKCU "Software\${APP_ID}"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}"
SectionEnd
