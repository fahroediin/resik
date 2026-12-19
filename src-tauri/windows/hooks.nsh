; Runs before the uninstaller removes resik.exe. An update keeps the schedules.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ${If} $DeleteAppDataCheckboxState = 1
      ExecWait '"$INSTDIR\resik.exe" --job remove-data'
    ${Else}
      ExecWait '"$INSTDIR\resik.exe" --job remove-schedules'
    ${EndIf}
  ${EndIf}
!macroend
