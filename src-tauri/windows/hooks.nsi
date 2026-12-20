; The app was called "My WorkDesk" before 1.3. Replace that copy; its data folder is shared and stays.
!macro NSIS_HOOK_PREINSTALL
  ReadRegStr $R7 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "My WorkDesk"
  IfFileExists "$LOCALAPPDATA\My WorkDesk\uninstall.exe" 0 hub_no_old
    ExecWait '"$LOCALAPPDATA\My WorkDesk\uninstall.exe" /S _?=$LOCALAPPDATA\My WorkDesk'
    Delete "$LOCALAPPDATA\My WorkDesk\uninstall.exe"
    RMDir "$LOCALAPPDATA\My WorkDesk"
  hub_no_old:
  SetOutPath $INSTDIR
!macroend
!macro NSIS_HOOK_POSTINSTALL
  StrCmp $R7 "" hub_no_run
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "My Desktop Hub" "$INSTDIR\my-workdesk.exe --minimized"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "My WorkDesk"
  hub_no_run:
!macroend
