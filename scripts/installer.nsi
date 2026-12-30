; Drop for Windows — Per-User NSIS Installer (Zero UAC Prompt)
Unicode True
!include "MUI2.nsh"

Name "Drop"
OutFile "..\dist\Drop-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Drop"
InstallDirRegKey HKCU "Software\Drop" "InstallDir"
RequestExecutionLevel user

!define MUI_ABORTWARNING
!define MUI_ICON "..\studio\src-tauri\icons\icon.ico"
!define MUI_UNICON "..\studio\src-tauri\icons\icon.ico"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\drop_studio.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch Drop Studio"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

!macro ShutdownDropCore
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File "shutdown_drop.ps1"
  nsExec::ExecToStack 'powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "$PLUGINSDIR\shutdown_drop.ps1"'
  Pop $0
  Pop $1
  SetOutPath "$TEMP"
!macroend

Section "Drop Application (Required)" SecMain
  SectionIn RO
  !insertmacro ShutdownDropCore

  SetOutPath "$INSTDIR"
  File "..\dist\drop_core.exe"
  File "..\dist\drop_studio.exe"
  File "..\dist\drop_tb_tap.dll"

  WriteRegStr HKCU "Software\Drop" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Classes\drop" "" "URL:Drop Protocol"
  WriteRegStr HKCU "Software\Classes\drop" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\drop\DefaultIcon" "" "$INSTDIR\drop_studio.exe,0"
  WriteRegStr HKCU "Software\Classes\drop\shell\open\command" "" '"$INSTDIR\drop_studio.exe" "%1"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Drop" "DisplayName" "Drop — Live Wallpapers & Widgets"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Drop" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Drop" "DisplayIcon" "$INSTDIR\drop_studio.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Drop" "Publisher" "Drop"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Drop" "DisplayVersion" "1.0.1"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Drop" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Drop" "NoRepair" 1

  CreateDirectory "$SMPROGRAMS\Drop"
  CreateShortcut "$SMPROGRAMS\Drop\Drop.lnk" "$INSTDIR\drop_studio.exe" "" "$INSTDIR\drop_studio.exe" 0
  CreateShortcut "$SMPROGRAMS\Drop\Uninstall Drop.lnk" "$INSTDIR\Uninstall.exe" "" "$INSTDIR\Uninstall.exe" 0

  WriteUninstaller "$INSTDIR\Uninstall.exe"
SectionEnd

Section "Start Drop Engine Silently on Windows Boot" SecStartup
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "DropCore" '"$INSTDIR\drop_core.exe" --silent'
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecMain} "Installs drop_core.exe and drop_studio.exe for your user account."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecStartup} "Launches the lightweight native engine silently to the System Tray at sign-in."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  !insertmacro ShutdownDropCore

  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "DropCore"
  DeleteRegKey HKCU "Software\Classes\drop"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Drop"
  DeleteRegKey HKCU "Software\Drop"

  Delete "$SMPROGRAMS\Drop\Drop.lnk"
  Delete "$SMPROGRAMS\Drop\Uninstall Drop.lnk"
  RMDir "$SMPROGRAMS\Drop"

  Delete "$INSTDIR\drop_core.exe"
  Delete "$INSTDIR\drop_studio.exe"
  Delete "$INSTDIR\drop_tb_tap.dll"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
