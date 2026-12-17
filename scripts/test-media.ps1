$ErrorActionPreference = 'Continue'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTask = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
  $_.Name -eq 'AsTask' -and $_.IsGenericMethod -and $_.GetParameters().Count -eq 1
} | Select-Object -First 1
Write-Output "AsTask found: $($asTask -ne $null)"
function Await($WinRtTask, $ResultType) {
  $net = $asTask.MakeGenericMethod($ResultType).Invoke($null, @($WinRtTask))
  $net.Wait(-1) | Out-Null
  $net.Result
}
[Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media, ContentType=WindowsRuntime] | Out-Null
[Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties, Windows.Media, ContentType=WindowsRuntime] | Out-Null
$mgr = Await ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
$sessions = @($mgr.GetSessions())
Write-Output "Session count: $($sessions.Count)"
foreach ($s in $sessions) {
  $app = [string]$s.SourceAppUserModelId
  $info = $s.GetPlaybackInfo()
  $status = $info.PlaybackStatus.ToString()
  $props = Await ($s.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
  Write-Output "  app=$app status=$status title=$($props.Title)"
}
