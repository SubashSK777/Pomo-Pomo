Unicode True
!include "MUI2.nsh"
!include "nsDialogs.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"

!ifndef VERSION
  !define VERSION "3.0.4"
!endif

!define APP_NAME "Pomo Pomo"
!define APP_EXE "Pomo Pomo.exe"
!define UNINSTALL_REG_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Pomo Pomo"
!define APP_REG_KEY "Software\Pomo Pomo"

Name "${APP_NAME} ${VERSION}"
OutFile "..\dist\Pomo-Pomo-v${VERSION}-Setup.exe"
InstallDir "$PROGRAMFILES64\Pomo Pomo"
InstallDirRegKey HKLM "${APP_REG_KEY}" "InstallDir"
RequestExecutionLevel admin
SetCompressor /SOLID lzma

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "CompanyName" "Subash Kumar K"
VIAddVersionKey "FileDescription" "${APP_NAME} Installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Copyright (c) Subash Kumar K"

!define MUI_ICON "installerIcon.ico"
!define MUI_UNICON "installerIcon.ico"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "installerHeader.bmp"
!define MUI_WELCOMEFINISHPAGE_BITMAP "installerSidebar.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "installerSidebar.bmp"
!define MUI_ABORTWARNING

Var DbDialog
Var DbLabel
Var DbHintLabel
Var DbDirEdit
Var DbBrowseBtn
Var DbFolder

Var UnDbDialog
Var UnDbInfoLabel
Var UnDbPathLabel
Var UnDbCheckbox
Var UnDbWarnLabel
Var unDbFolder
Var DeleteStudyDb

!define MUI_WELCOMEPAGE_TITLE "Welcome to Pomo Pomo v${VERSION} Setup"
!define MUI_WELCOMEPAGE_TEXT "Setup will guide you through installing Pomo Pomo (Native Rust Edition) on your computer.$\r$\n$\r$\nYou can choose both the installation folder and where to save your local study database.$\r$\n$\r$\nClick Next to continue."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
Page custom DatabaseLocationPageCreate DatabaseLocationPageLeave
!insertmacro MUI_PAGE_INSTFILES

Function LaunchPomoPomoNonBlocking
  Exec '"$WINDIR\explorer.exe" "$INSTDIR\${APP_EXE}"'
FunctionEnd

!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Run Pomo Pomo"
!define MUI_FINISHPAGE_RUN_FUNCTION "LaunchPomoPomoNonBlocking"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_WELCOME
UninstPage custom un.DatabaseCleanupPageCreate un.DatabaseCleanupPageLeave
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_UNPAGE_FINISH

!insertmacro MUI_LANGUAGE "English"

Function .onInit
  ${If} ${RunningX64}
    SetRegView 64
  ${EndIf}
  ReadRegStr $0 HKLM "${APP_REG_KEY}" "DatabaseDir"
  ${If} $0 != ""
    StrCpy $DbFolder $0
  ${Else}
    SetShellVarContext current
    ${If} ${FileExists} "$APPDATA\pomo-pomo\study.db"
      StrCpy $DbFolder "$APPDATA\pomo-pomo"
    ${Else}
      StrCpy $DbFolder "$APPDATA\pomo-pomo"
    ${EndIf}
    SetShellVarContext all
  ${EndIf}
FunctionEnd

Function DatabaseLocationPageCreate
  !insertmacro MUI_HEADER_TEXT "Choose Database Location" "Choose the folder where Pomo Pomo will store your study database (study.db)."
  nsDialogs::Create 1018
  Pop $DbDialog
  ${If} $DbDialog == error
    Abort
  ${EndIf}

  ${NSD_CreateLabel} 0 0 100% 24u "Select the folder where Pomo Pomo should store your local SQLite study database file (study.db)."
  Pop $DbLabel

  ${NSD_CreateDirRequest} 0 34u 235u 14u "$DbFolder"
  Pop $DbDirEdit

  ${NSD_CreateBrowseButton} 242u 33u 58u 15u "Browse..."
  Pop $DbBrowseBtn
  ${NSD_OnClick} $DbBrowseBtn DatabaseBrowseClick

  ${NSD_CreateLabel} 0 58u 100% 30u "Existing study data in the chosen folder will be preserved. Choose a user-writable folder (such as AppData, Documents, or a personal drive)."
  Pop $DbHintLabel

  nsDialogs::Show
FunctionEnd

Function DatabaseBrowseClick
  ${NSD_GetText} $DbDirEdit $0
  nsDialogs::SelectFolderDialog "Select Folder for Pomo Pomo Study Database" "$0"
  Pop $1
  ${If} $1 != "error"
    ${NSD_SetText} $DbDirEdit "$1"
  ${EndIf}
FunctionEnd

Function DatabaseLocationPageLeave
  ${NSD_GetText} $DbDirEdit $DbFolder
  ${If} $DbFolder == ""
    MessageBox MB_OK|MB_ICONEXCLAMATION "Please select a valid folder for your study database."
    Abort
  ${EndIf}
FunctionEnd

Section "Install"
  FindWindow $0 "PomoPomoPillWindow" ""
  ${If} $0 != 0
    SendMessage $0 0x0010 0 0
    Sleep 1000
  ${EndIf}
  SetShellVarContext all
  SetOutPath "$INSTDIR"
  File "..\dist\Pomo Pomo.exe"

  CreateDirectory "$DbFolder"
  CreateDirectory "$INSTDIR\resources"
  Delete "$INSTDIR\resources\db-location.txt"
  FileOpen $0 "$INSTDIR\resources\db-location.txt" w
  FileWriteByte $0 0xFF
  FileWriteByte $0 0xFE
  FileWriteUTF16LE $0 "$DbFolder"
  FileClose $0

  WriteUninstaller "$INSTDIR\Uninstall Pomo Pomo.exe"

  CreateShortcut "$DESKTOP\Pomo Pomo.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  CreateDirectory "$SMPROGRAMS\Pomo Pomo"
  CreateShortcut "$SMPROGRAMS\Pomo Pomo\Pomo Pomo.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  CreateShortcut "$SMPROGRAMS\Pomo Pomo\Uninstall Pomo Pomo.lnk" "$INSTDIR\Uninstall Pomo Pomo.exe"

  WriteRegStr HKLM "${APP_REG_KEY}" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "${APP_REG_KEY}" "DatabaseDir" "$DbFolder"
  WriteRegStr HKLM "${UNINSTALL_REG_KEY}" "DisplayName" "${APP_NAME} ${VERSION}"
  WriteRegStr HKLM "${UNINSTALL_REG_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINSTALL_REG_KEY}" "Publisher" "Subash Kumar K"
  WriteRegStr HKLM "${UNINSTALL_REG_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE}"
  WriteRegStr HKLM "${UNINSTALL_REG_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINSTALL_REG_KEY}" "UninstallString" '"$INSTDIR\Uninstall Pomo Pomo.exe"'
  WriteRegStr HKLM "${UNINSTALL_REG_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall Pomo Pomo.exe" /S'
  WriteRegDWORD HKLM "${UNINSTALL_REG_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINSTALL_REG_KEY}" "NoRepair" 1

  SetShellVarContext current
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Pomo Pomo" '"$INSTDIR\${APP_EXE}" --startup'
  SetShellVarContext all
SectionEnd

Function un.onInit
  ${If} ${RunningX64}
    SetRegView 64
  ${EndIf}
  StrCpy $DeleteStudyDb "0"
  ReadRegStr $unDbFolder HKLM "${APP_REG_KEY}" "DatabaseDir"
  ${If} $unDbFolder == ""
    SetShellVarContext current
    StrCpy $unDbFolder "$APPDATA\pomo-pomo"
    SetShellVarContext all
  ${EndIf}
FunctionEnd

Function un.DatabaseCleanupPageCreate
  !insertmacro MUI_HEADER_TEXT "Study Database Options" "Choose whether to keep or delete your local study history database."
  nsDialogs::Create 1018
  Pop $UnDbDialog
  ${If} $UnDbDialog == error
    Abort
  ${EndIf}

  ${NSD_CreateLabel} 0 0 100% 24u "By default, Pomo Pomo keeps your study history intact so you can reinstall anytime without losing streaks."
  Pop $UnDbInfoLabel

  ${NSD_CreateLabel} 0 28u 100% 24u "Database location:$\r$\n$unDbFolder\study.db"
  Pop $UnDbPathLabel

  ${NSD_CreateCheckbox} 0 60u 100% 14u "Also delete my local study database (study.db)"
  Pop $UnDbCheckbox

  ${NSD_CreateLabel} 0 82u 100% 24u "Warning: Checking this option permanently deletes your local study.db file."
  Pop $UnDbWarnLabel

  nsDialogs::Show
FunctionEnd

Function un.DatabaseCleanupPageLeave
  ${NSD_GetState} $UnDbCheckbox $0
  ${If} $0 == ${BST_CHECKED}
    StrCpy $DeleteStudyDb "1"
  ${Else}
    StrCpy $DeleteStudyDb "0"
  ${EndIf}
FunctionEnd

Section "Uninstall"
  SetShellVarContext all
  Delete "$DESKTOP\Pomo Pomo.lnk"
  Delete "$SMPROGRAMS\Pomo Pomo\Pomo Pomo.lnk"
  Delete "$SMPROGRAMS\Pomo Pomo\Uninstall Pomo Pomo.lnk"
  RMDir "$SMPROGRAMS\Pomo Pomo"

  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\Uninstall Pomo Pomo.exe"
  Delete "$INSTDIR\resources\db-location.txt"
  RMDir "$INSTDIR\resources"
  RMDir "$INSTDIR"

  DeleteRegKey HKLM "${UNINSTALL_REG_KEY}"
  DeleteRegKey HKLM "${APP_REG_KEY}"
  SetShellVarContext current
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Pomo Pomo"
  SetShellVarContext all

  ${If} $DeleteStudyDb == "1"
  ${AndIf} $unDbFolder != ""
    Delete "$unDbFolder\study.db"
    Delete "$unDbFolder\study.db-wal"
    Delete "$unDbFolder\study.db-shm"
    Delete "$unDbFolder\study.db.tmp"
    Delete "$unDbFolder\study.db.pre-import.bak"
    RMDir "$unDbFolder"
  ${EndIf}
SectionEnd
