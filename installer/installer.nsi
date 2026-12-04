; Installer ControlCenter (Infinix GT) — NSIS + Modern UI 2.
; Dibangun oleh build-installer.ps1:  makensis /DVERSION=x.y.z installer.nsi

Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !define VERSION "1.0.0"
!endif
!define APP      "ControlCenter"
!define EXE      "ControlCenter.exe"
!define TASK     "InfinixControlCenter"
!define UNINST   "Software\Microsoft\Windows\CurrentVersion\Uninstall\InfinixControlCenter"
!define ROOT     ".."
; ControlCenter bawaan pabrik (MSI) — sebaiknya dilepas agar tidak berebut hardware.
!define OLD_GUID "{2B109E8F-9E1E-4261-A5FA-CED716DA296B}"
!define OLD_KEY  "Software\Microsoft\Windows\CurrentVersion\Uninstall\${OLD_GUID}"
!define OLD_DIR  "$PROGRAMFILES64\ControlCenter"

Name "${APP}"
OutFile "${ROOT}\dist\ControlCenter-${VERSION}-setup.exe"
; Folder berbeda dari ControlCenter bawaan ($PROGRAMFILES64\ControlCenter).
InstallDir "$PROGRAMFILES64\Infinix\${APP}"
InstallDirRegKey HKLM "${UNINST}" "InstallLocation"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
BrandingText "${APP} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "CompanyName" "Infinix GT"
VIAddVersionKey "FileDescription" "${APP} Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" ""

!define MUI_ICON   "${ROOT}\assets\app.ico"
!define MUI_UNICON "${ROOT}\assets\app.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Jalankan ${APP}"

!insertmacro MUI_PAGE_WELCOME
Page custom OldControlCenterPage
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Indonesian"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "${APP} hanya untuk Windows 64-bit."
    Abort
  ${EndIf}
  SetRegView 64
  !insertmacro MUI_LANGDLL_DISPLAY
FunctionEnd

Function un.onInit
  SetRegView 64
FunctionEnd

; ---------------------------------------------------------- ControlCenter lama

; $0 = 1 bila ControlCenter bawaan masih terpasang.
Function OldInstalled
  StrCpy $0 0
  ReadRegStr $1 HKLM "${OLD_KEY}" "DisplayName"
  ${If} $1 != ""
    StrCpy $0 1
  ${EndIf}
  ${If} ${FileExists} "${OLD_DIR}\ControlCenter.exe"
    StrCpy $0 1
  ${EndIf}
FunctionEnd

Function OldControlCenterPage
  Call OldInstalled
  ${If} $0 != 1
    Return
  ${EndIf}
  MessageBox MB_YESNOCANCEL|MB_ICONEXCLAMATION \
    "ControlCenter bawaan pabrik masih terpasang di:$\r$\n${OLD_DIR}$\r$\n$\r$\nKedua aplikasi mengakses EC, lampu keyboard dan light bar yang sama sehingga bisa bentrok. Setelan lama (warna, mode) diimpor otomatis saat aplikasi baru pertama kali dibuka.$\r$\n$\r$\nUninstall ControlCenter lama sekarang?$\r$\n$\r$\nYes  = jalankan uninstaller lama$\r$\nNo  = lanjut tanpa uninstall (tidak disarankan)$\r$\nCancel  = batalkan instalasi" \
    IDYES uninstall IDNO skip
  Quit

  uninstall:
    nsExec::Exec 'taskkill /F /IM ControlCenter.exe'
    Pop $1
    ReadRegStr $1 HKLM "${OLD_KEY}" "DisplayName"
    ${If} $1 != ""
      ; Setara dengan "${OLD_DIR}\Unistall.exe.lnk" (MSI /x).
      ExecWait '"$SYSDIR\msiexec.exe" /x ${OLD_GUID}'
    ${ElseIf} ${FileExists} "${OLD_DIR}\Unistall.exe.lnk"
      ExecShellWait "open" "${OLD_DIR}\Unistall.exe.lnk"
    ${EndIf}
    Call OldInstalled
    ${If} $0 == 1
      MessageBox MB_OK|MB_ICONINFORMATION "ControlCenter lama belum terlepas. Instalasi tetap dilanjutkan; uninstall manual nanti lewat Settings > Apps."
    ${EndIf}
  skip:
FunctionEnd

; ---------------------------------------------------------------- instalasi

; Tutup instance aplikasi ini (exe di $INSTDIR) agar bisa ditimpa.
!macro StopApp
  nsExec::Exec `powershell -NoProfile -Command "Get-Process ControlCenter -ErrorAction SilentlyContinue | Where-Object { $$_.Path -like '$INSTDIR\*' } | Stop-Process -Force"`
  Pop $0
  Sleep 800
!macroend

Section "!${APP}" SecMain
  SectionIn RO
  !insertmacro StopApp
  SetOutPath "$INSTDIR"
  File "${ROOT}\target\release\${EXE}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\${APP}"
  CreateShortcut "$SMPROGRAMS\${APP}\${APP}.lnk" "$INSTDIR\${EXE}"
  CreateShortcut "$SMPROGRAMS\${APP}\Uninstall ${APP}.lnk" "$INSTDIR\Uninstall.exe"

  WriteRegStr   HKLM "${UNINST}" "DisplayName" "${APP} (Infinix GT)"
  WriteRegStr   HKLM "${UNINST}" "DisplayVersion" "${VERSION}"
  WriteRegStr   HKLM "${UNINST}" "Publisher" "Infinix GT"
  WriteRegStr   HKLM "${UNINST}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr   HKLM "${UNINST}" "InstallLocation" "$INSTDIR"
  WriteRegStr   HKLM "${UNINST}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr   HKLM "${UNINST}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKLM "${UNINST}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINST}" "NoRepair" 1
  SectionGetSize ${SecMain} $0
  WriteRegDWORD HKLM "${UNINST}" "EstimatedSize" $0
SectionEnd

Section "Shortcut desktop" SecDesktop
  CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\${EXE}"
SectionEnd

; Sama dengan yang didaftarkan aplikasi (autostart.rs): tugas terjadwal
; ONLOGON dengan hak tertinggi, tanpa prompt UAC saat login.
Section "Jalankan saat login Windows" SecAutostart
  nsExec::Exec 'schtasks.exe /Create /TN "${TASK}" /TR "\"$INSTDIR\${EXE}\" -minimized" /SC ONLOGON /DELAY 0000:03 /RL HIGHEST /F'
  Pop $0
SectionEnd

LangString DESC_Main      ${LANG_ENGLISH}    "Application files (required)."
LangString DESC_Main      ${LANG_INDONESIAN} "File aplikasi (wajib)."
LangString DESC_Desktop   ${LANG_ENGLISH}    "Create a desktop shortcut."
LangString DESC_Desktop   ${LANG_INDONESIAN} "Buat shortcut di desktop."
LangString DESC_Autostart ${LANG_ENGLISH}    "Start minimized to tray when you sign in."
LangString DESC_Autostart ${LANG_INDONESIAN} "Mulai di tray (minimized) saat login."

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecMain}      $(DESC_Main)
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop}   $(DESC_Desktop)
  !insertmacro MUI_DESCRIPTION_TEXT ${SecAutostart} $(DESC_Autostart)
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  !insertmacro StopApp
  nsExec::Exec 'schtasks.exe /Delete /TN "${TASK}" /F'
  Pop $0
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  RMDir "$PROGRAMFILES64\Infinix"
  Delete "$SMPROGRAMS\${APP}\${APP}.lnk"
  Delete "$SMPROGRAMS\${APP}\Uninstall ${APP}.lnk"
  RMDir "$SMPROGRAMS\${APP}"
  Delete "$DESKTOP\${APP}.lnk"
  DeleteRegKey HKLM "${UNINST}"
  ; Setelan pengguna (%APPDATA%\InfinixControlCenter) sengaja dibiarkan.
SectionEnd
