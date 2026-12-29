Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "x64.nsh"

!define APP_PATH "Software\Microsoft\Windows\CurrentVersion\App Paths\Kite.exe"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Kite"
Name "Kite"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\Kite"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Kite"
VIAddVersionKey "CompanyName" "Kite contributors"
VIAddVersionKey "FileDescription" "Kite Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Copyright (c) Kite contributors"

!define MUI_ICON "../../assets/kite.ico"
!define MUI_UNICON "../../assets/kite.ico"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Kite.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"

Function .onInit
    ${IfNot} ${RunningX64}
        MessageBox MB_ICONSTOP|MB_OK "Kite requires 64-bit Windows." /SD IDOK
        Abort
    ${EndIf}
FunctionEnd

; Check all executables before replacing or removing any of them.
!macro CheckAvailable FileName
    ${If} ${FileExists} "$INSTDIR\${FileName}"
        ClearErrors
        FileOpen $0 "$INSTDIR\${FileName}" a
        ${If} ${Errors}
            MessageBox MB_ICONSTOP|MB_OK "Close Kite and Kensaku before continuing." /SD IDOK
            Abort
        ${EndIf}
        FileClose $0
    ${EndIf}
!macroend

!macro CheckExecutables
    !insertmacro CheckAvailable "Kite.exe"
    !insertmacro CheckAvailable "kensaku-cli.exe"
    !insertmacro CheckAvailable "kensaku-daemon.exe"
!macroend

Section "Kite"
    SetShellVarContext current
    SetRegView 64
    !insertmacro CheckExecutables
    ClearErrors
    SetOutPath "$INSTDIR"
    File "${STAGING}\Kite.exe"
!ifndef SKIP_KENSAKU
    File "${STAGING}\kensaku-cli.exe"
    File "${STAGING}\kensaku-daemon.exe"
    File "${STAGING}\KENSAKU_LICENSE"
    File "${STAGING}\kensaku-backend.md"
!endif
    File "${STAGING}\LICENSE"
    File "${STAGING}\README.md"
    SetOutPath "$INSTDIR\icons"
    File "${STAGING}\icons\kite-icon-master.png"

    SetOutPath "$INSTDIR"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "Kite"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "Kite contributors"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\Kite.exe"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1

    ; Match explorer_integration::register_start_menu_shortcut.
    WriteRegStr HKCU "${APP_PATH}" "" "$INSTDIR\Kite.exe"
    WriteRegStr HKCU "${APP_PATH}" "Path" "$INSTDIR"
    CreateShortcut "$SMPROGRAMS\Kite.lnk" "$INSTDIR\Kite.exe" "" "$INSTDIR\Kite.exe" 0
    IfErrors 0 +2
        Abort "Failed to register Kite in the Start menu."
    System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Section "Uninstall"
    SetShellVarContext current
    SetRegView 64
    !insertmacro CheckExecutables
    ClearErrors
    Delete "$INSTDIR\Kite.exe"
    Delete "$INSTDIR\kensaku-cli.exe"
    Delete "$INSTDIR\kensaku-daemon.exe"
    IfErrors 0 +2
        Abort "Close Kite and Kensaku before uninstalling."

    ; A portable copy can take over both registrations from its settings.
    ReadRegStr $0 HKCU "${APP_PATH}" ""
    ; The uninstaller may receive a short path or a redirected system path.
    ReadRegStr $1 HKCU "${UNINSTALL_KEY}" "InstallLocation"
    ${If} $1 != ""
    ${AndIf} $0 == "$1\Kite.exe"
        Delete "$SMPROGRAMS\Kite.lnk"
        DeleteRegKey HKCU "${APP_PATH}"
        System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
    ${EndIf}
    DeleteRegKey HKCU "${UNINSTALL_KEY}"
    Delete "$INSTDIR\KENSAKU_LICENSE"
    Delete "$INSTDIR\kensaku-backend.md"
    Delete "$INSTDIR\LICENSE"
    Delete "$INSTDIR\README.md"
    Delete "$INSTDIR\icons\kite-icon-master.png"
    RMDir "$INSTDIR\icons"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
SectionEnd
