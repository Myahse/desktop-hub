; Momo runs on his own: stop him before his files are replaced or removed, or the
; installer can't overwrite momo-pet.exe and he keeps his old version.
; Desktop Hub starts him again when desktop mode starts.
!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec 'taskkill /F /IM momo-pet.exe'
  Sleep 800
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'taskkill /F /IM momo-pet.exe'
  Sleep 800
!macroend
