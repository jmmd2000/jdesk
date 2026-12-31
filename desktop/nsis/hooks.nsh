; What the setup program of Tauri does on top, for the part of jdesk that is in WSL. See docs/system/window.md.

!macro RemoveFromWsl
  ; This program is a 32-bit one, and Windows shows it the 64-bit wsl.exe only under this name.
  StrCpy $R1 "$WINDIR\Sysnative\wsl.exe"
  System::Call 'kernel32::SetEnvironmentVariable(t "WSL_UTF8", t "1")'
  nsExec::Exec /TIMEOUT=60000 '"$R1" --cd ~ --exec /usr/bin/test -x .local/bin/jdesk'
  Pop $R0
  ${If} $R0 == 0
    MessageBox MB_YESNO|MB_ICONQUESTION "Remove jdesk from WSL too?$\r$\n$\r$\nYour chats and backups stay." /SD IDNO IDNO keep_in_wsl
    nsExec::ExecToLog '"$R1" --cd ~ --exec .local/bin/jdesk uninstall'
    Pop $R0
    ${If} $R0 != 0
      MessageBox MB_OK|MB_ICONEXCLAMATION "jdesk is still in WSL. To remove it, run this in a WSL terminal:$\r$\n$\r$\n~/.local/bin/jdesk uninstall" /SD IDOK
    ${EndIf}
    keep_in_wsl:
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; An update can run the uninstaller of the old version, and must leave WSL alone. It runs that file where it is.
  ; When the user uninstalls jdesk, the uninstaller first copies itself to a temporary folder under another name.
  ${If} $EXEFILE != "uninstall.exe"
  ${AndIf} $UpdateMode <> 1
  ${AndIf} $PassiveMode <> 1
  ${AndIfNot} ${Silent}
    !insertmacro RemoveFromWsl
  ${EndIf}
!macroend
