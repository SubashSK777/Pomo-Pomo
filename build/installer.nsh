!include "nsDialogs.nsh"
!include "LogicLib.nsh"

!ifndef BUILD_UNINSTALLER
  Var DbDialog
  Var DbLabel
  Var DbHintLabel
  Var DbDirEdit
  Var DbBrowseBtn
  Var DbFolder

  !macro customInit
    ReadRegStr $0 HKLM "Software\Pomo Pomo" "DatabaseDir"
    ${If} $0 != ""
      StrCpy $DbFolder $0
    ${Else}
      SetShellVarContext current
      ${If} ${FileExists} "$APPDATA\pomo-pomo\study.db"
        StrCpy $DbFolder "$APPDATA\pomo-pomo"
      ${Else}
        StrCpy $DbFolder "$APPDATA\Pomo Pomo"
      ${EndIf}
      SetShellVarContext all
    ${EndIf}
  !macroend

  !macro customWelcomePage
    !define MUI_WELCOMEPAGE_TITLE "Welcome to Pomo Pomo Setup"
    !define MUI_WELCOMEPAGE_TEXT "Setup will guide you through installing Pomo Pomo on your computer.$\r$\n$\r$\nYou can choose both the installation folder and where to save your local study database.$\r$\n$\r$\nClick Next to continue."
    !insertmacro MUI_PAGE_WELCOME
  !macroend

  !macro customPageAfterChangeDir
    Page custom DatabaseLocationPageCreate DatabaseLocationPageLeave

    Function DatabaseLocationPageCreate
      ${if} ${isUpdated}
        Abort
      ${endif}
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
  !macroend

  !macro customFinishPage
    Function LaunchPomoPomoNonBlocking
      Exec '"$WINDIR\explorer.exe" "$INSTDIR\${APP_EXECUTABLE_FILENAME}"'
    FunctionEnd

    !define MUI_FINISHPAGE_RUN
    !define MUI_FINISHPAGE_RUN_TEXT "Run Pomo Pomo"
    !define MUI_FINISHPAGE_RUN_FUNCTION "LaunchPomoPomoNonBlocking"
    !insertmacro MUI_PAGE_FINISH
  !macroend

  !macro customInstall
    CreateDirectory "$DbFolder"
    CreateDirectory "$INSTDIR\resources"
    Delete "$INSTDIR\resources\db-location.txt"
    FileOpen $0 "$INSTDIR\resources\db-location.txt" w
    FileWriteByte $0 0xFF
    FileWriteByte $0 0xFE
    FileWriteUTF16LE $0 "$DbFolder"
    FileClose $0
    WriteRegStr HKLM "Software\Pomo Pomo" "DatabaseDir" "$DbFolder"
  !macroend
!else
  Var UnDbDialog
  Var UnDbInfoLabel
  Var UnDbPathLabel
  Var UnDbCheckbox
  Var UnDbWarnLabel
  Var unDbFolder
  Var DeleteStudyDb

  !macro customUnInit
    StrCpy $DeleteStudyDb "0"
    ReadRegStr $unDbFolder HKLM "Software\Pomo Pomo" "DatabaseDir"
    ${If} $unDbFolder == ""
      SetShellVarContext current
      ${If} ${FileExists} "$APPDATA\pomo-pomo\study.db"
        StrCpy $unDbFolder "$APPDATA\pomo-pomo"
      ${Else}
        StrCpy $unDbFolder "$APPDATA\Pomo Pomo"
      ${EndIf}
      SetShellVarContext all
    ${EndIf}
  !macroend

  !macro customUnWelcomePage
    !insertmacro MUI_UNPAGE_WELCOME
    UninstPage custom un.DatabaseCleanupPageCreate un.DatabaseCleanupPageLeave

    Function un.DatabaseCleanupPageCreate
      ${if} ${isUpdated}
        Abort
      ${endif}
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
      ${If} $DeleteStudyDb == "1"
        ${NSD_Check} $UnDbCheckbox
      ${EndIf}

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
  !macroend

  !macro customUnInstall
    Delete "$INSTDIR\resources\db-location.txt"
    DeleteRegKey HKLM "Software\Pomo Pomo"
    ${If} $DeleteStudyDb == "1"
    ${AndIf} $unDbFolder != ""
      ${ifNot} ${isUpdated}
        Delete "$unDbFolder\study.db"
        Delete "$unDbFolder\study.db.tmp"
        Delete "$unDbFolder\study.db.pre-import.bak"
        RMDir "$unDbFolder"
      ${endif}
    ${EndIf}
  !macroend
!endif
