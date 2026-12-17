<#
  Desktop Hub: start with Windows.

  Puts a shortcut in your Startup folder that opens Desktop Hub straight into desktop mode
  (taskbar, island and widgets; the Hub window stays put away) each time you sign in.

    .\startup.ps1            turn it on
    .\startup.ps1 -Remove    turn it off
    .\startup.ps1 -Status    show whether it's on

  Nothing else is changed: no registry keys, no scheduled tasks, no admin rights needed.
  It looks for the installed app first (%LOCALAPPDATA%\Desktop Hub), then for a local build.
#>
param(
    [switch]$Remove,
    [switch]$Status,
    # Use a different desktop-hub.exe (otherwise it's found automatically).
    [string]$Exe
)

$ErrorActionPreference = 'Stop'
$startup = [Environment]::GetFolderPath('Startup')
$link = Join-Path $startup 'Desktop Hub.lnk'

if ($Status) {
    if (Test-Path $link) {
        $target = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
        Write-Host "On: $($target.TargetPath) $($target.Arguments)"
    } else {
        Write-Host 'Off: Desktop Hub does not start with Windows.'
    }
    return
}

if ($Remove) {
    if (Test-Path $link) {
        Remove-Item $link -Force
        Write-Host 'Off: Desktop Hub will no longer start with Windows.'
    } else {
        Write-Host 'It was already off.'
    }
    return
}

if (-not $Exe) {
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA 'Desktop Hub\desktop-hub.exe'),
        (Join-Path $PSScriptRoot '..\src-tauri\target\release\desktop-hub.exe')
    )
    $Exe = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $Exe -or -not (Test-Path $Exe)) {
    throw 'desktop-hub.exe not found. Install Desktop Hub first (the setup from the Releases page), or pass -Exe <path>.'
}
$Exe = (Resolve-Path $Exe).Path

$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($link)
$shortcut.TargetPath = $Exe
$shortcut.Arguments = '--desktop'
$shortcut.WorkingDirectory = Split-Path $Exe
$shortcut.IconLocation = "$Exe,0"
$shortcut.Description = 'Desktop Hub: open in desktop mode at sign-in'
$shortcut.Save()

Write-Host "On: Desktop Hub will start in desktop mode when you sign in."
Write-Host "    Shortcut: $link"
Write-Host "    Turn it off with: .\startup.ps1 -Remove"
