!macro NSIS_HOOK_PREINSTALL
  ${If} ${FileExists} "$INSTDIR\portable.flag"
    ${If} ${Silent}
      System::Call 'kernel32::AttachConsole(i -1)i.r0'
      ${If} $0 <> 0
        System::Call 'kernel32::GetStdHandle(i -11)i.r0'
        System::Call 'kernel32::SetConsoleTextAttribute(i r0, i 0x0004)'
        FileWrite $0 "$(portableFolderConflict)$\n"
      ${EndIf}
      SetErrorLevel 2
      Abort
    ${Else}
      MessageBox MB_ICONSTOP "$(portableFolderConflict)"
      Abort "$(portableFolderConflict)"
    ${EndIf}
  ${EndIf}
!macroend
