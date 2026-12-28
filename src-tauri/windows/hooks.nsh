; Momo runs on his own: stop him before his files are replaced or removed, or the
; installer can't overwrite momo-pet.exe and he keeps his old version.
; Desktop Hub starts him again when desktop mode starts.
;
; Desktop Hub too: Windows can hold on to its file for a while after it stops, and a silent
; install then skips that file without a word (the old version stays). So wait until each
; file can be written, 15 seconds at most.
!macro WAIT_UNTIL_FREE file
  !define FreeID ${__LINE__}
  StrCpy $R8 0
  free_try_${FreeID}:
    IfFileExists "$INSTDIR\${file}" 0 free_done_${FreeID}
    ClearErrors
    FileOpen $R9 "$INSTDIR\${file}" a
    IfErrors 0 free_close_${FreeID}
    IntOp $R8 $R8 + 1
    IntCmp $R8 75 free_done_${FreeID} 0 free_done_${FreeID}
    Sleep 200
    Goto free_try_${FreeID}
  free_close_${FreeID}:
    FileClose $R9
  free_done_${FreeID}:
    ClearErrors
  !undef FreeID
!macroend

!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec 'taskkill /F /IM momo-pet.exe'
  Pop $R9
  nsExec::Exec 'taskkill /F /IM desktop-hub.exe'
  Pop $R9
  Sleep 800
  !insertmacro WAIT_UNTIL_FREE "desktop-hub.exe"
  !insertmacro WAIT_UNTIL_FREE "momo-pet.exe"
  !insertmacro WAIT_UNTIL_FREE "desktop-hub-recover.exe"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'taskkill /F /IM momo-pet.exe'
  Sleep 800
!macroend
