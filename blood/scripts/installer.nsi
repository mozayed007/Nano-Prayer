; NanoPrayer (Native Blood Edition) - Per-user NSIS 3 Unicode installer
Unicode true
SetCompressor /SOLID lzma
RequestExecutionLevel user

!include "MUI2.nsh"
!include "FileFunc.nsh"

!ifndef APP_VERSION
  !define APP_VERSION "0.1.22"
!endif
!ifndef SRC_EXE
  !define SRC_EXE "..\dist\nanoprayer.exe"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "..\..\release-assets\v${APP_VERSION}\NanoPrayer_v${APP_VERSION}_blood_setup.exe"
!endif

!define APP_NAME "NanoPrayer (Native Blood Edition)"
!define APP_PUBLISHER "Mo Zayed"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\NanoPrayerBlood"
!define SM_FOLDER "$SMPROGRAMS\NanoPrayer (Blood)"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\NanoPrayer Blood"
InstallDirRegKey HKCU "${UNINSTALL_KEY}" "InstallLocation"
BrandingText "NanoPrayer ${APP_VERSION}"

VIProductVersion "${APP_VERSION}.0"
VIAddVersionKey /LANG=1033 "ProductName" "NanoPrayer"
VIAddVersionKey /LANG=1033 "FileDescription" "NanoPrayer (Native Blood Edition) Setup"
VIAddVersionKey /LANG=1033 "FileVersion" "${APP_VERSION}"
VIAddVersionKey /LANG=1033 "ProductVersion" "${APP_VERSION}"
VIAddVersionKey /LANG=1033 "CompanyName" "${APP_PUBLISHER}"

!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\nanoprayer.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch NanoPrayer"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "NanoPrayer (required)" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "/oname=nanoprayer.exe" "${SRC_EXE}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Start Menu shortcuts
  CreateDirectory "${SM_FOLDER}"
  CreateShortcut "${SM_FOLDER}\NanoPrayer (Blood).lnk" "$INSTDIR\nanoprayer.exe" "" "$INSTDIR\nanoprayer.exe" 0
  CreateShortcut "${SM_FOLDER}\Uninstall NanoPrayer (Blood).lnk" "$INSTDIR\Uninstall.exe" "" "$INSTDIR\Uninstall.exe" 0

  ; Uninstall registry entry (HKCU)
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\nanoprayer.exe,0"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1

  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" "$0"
SectionEnd

Section "Desktop Shortcut" SecDesktop
  CreateShortcut "$DESKTOP\NanoPrayer (Blood).lnk" "$INSTDIR\nanoprayer.exe" "" "$INSTDIR\nanoprayer.exe" 0
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\nanoprayer.exe"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  Delete "${SM_FOLDER}\NanoPrayer (Blood).lnk"
  Delete "${SM_FOLDER}\Uninstall NanoPrayer (Blood).lnk"
  RMDir "${SM_FOLDER}"

  Delete "$DESKTOP\NanoPrayer (Blood).lnk"

  ; Remove extracted audio cache; preserve %APPDATA%\NanoPrayer\settings.conf
  Delete "$LOCALAPPDATA\NanoPrayer\assets\adhan.mp3"
  Delete "$LOCALAPPDATA\NanoPrayer\assets\adhan_fajr.mp3"
  Delete "$LOCALAPPDATA\NanoPrayer\assets\classic_alarm.mp3"
  RMDir "$LOCALAPPDATA\NanoPrayer\assets"
  RMDir "$LOCALAPPDATA\NanoPrayer"

  DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
