; NSIS hooks for the Windows setup.exe (bundle.windows.nsis.installerHooks).
;
; Up to the first 0.2.0 build no bundle.publisher was set, so Tauri used
; "anarchy" from the app identifier. Tauri's installer keeps the chosen install
; folder under Software\<publisher>\<product>, so a new publisher alone would
; lose it: an update would go to the default folder and leave the old copy
; behind, and "uninstall before installing" would fail on an empty path.
; Carry the folder over from the old key, then remove that key.
;
; The names are literals because this file is included before the template
; defines PRODUCTNAME and MANUFACTURER.

!define LSM_OLD_KEY "Software\anarchy\Liquid Storage Manager"
!define LSM_NEW_KEY "Software\Dip Chowdhury\Liquid Storage Manager"

Function LsmCarryOverInstallDir
  Push $0
  Push $1
  ReadRegStr $0 HKCU "${LSM_NEW_KEY}" ""
  ReadRegStr $1 HKCU "${LSM_OLD_KEY}" ""
  ${If} $0 == ""
  ${AndIf} $1 != ""
    WriteRegStr HKCU "${LSM_NEW_KEY}" "" $1
    ; Any other value came from /D= or the folder page, so leave it alone.
    ${If} $INSTDIR == "$LOCALAPPDATA\Liquid Storage Manager"
      StrCpy $INSTDIR $1
    ${EndIf}
  ${EndIf}
  Pop $1
  Pop $0
FunctionEnd

; Interactive and passive installs: before the first page.
!define MUI_CUSTOMFUNCTION_GUIINIT LsmCarryOverInstallDir

; Silent installs have no GUI init. In the other modes the new key is already
; set by now, so this does nothing. The template has already run SetOutPath.
!macro NSIS_HOOK_PREINSTALL
  Call LsmCarryOverInstallDir
  SetOutPath $INSTDIR
  ${If} $INSTDIR != "$LOCALAPPDATA\Liquid Storage Manager"
    RMDir "$LOCALAPPDATA\Liquid Storage Manager" ; only removes an empty folder
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  DeleteRegValue HKCU "${LSM_OLD_KEY}" ""
  DeleteRegValue HKCU "${LSM_OLD_KEY}" "Installer Language"
  DeleteRegKey /ifempty HKCU "${LSM_OLD_KEY}"
  DeleteRegKey /ifempty HKCU "Software\anarchy"
!macroend
