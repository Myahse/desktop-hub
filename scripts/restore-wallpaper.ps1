# Puts back the Windows wallpaper the app's old "ambient wash" replaced.
# Default: the image Windows had just before (img19.jpg). Pass another path to choose.
param([string]$Path = 'C:\Windows\Web\Wallpaper\Windows\img19.jpg')

if (-not (Test-Path $Path)) { Write-Error "Not found: $Path"; exit 1 }
Add-Type -Namespace Win -Name Desk -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
public static extern bool SystemParametersInfo(uint action, uint param, string value, uint flags);
'@
# SPI_SETDESKWALLPAPER, save to the profile and tell every window
if ([Win.Desk]::SystemParametersInfo(0x14, 0, $Path, 0x3)) {
    Write-Host "Wallpaper restored: $Path"
} else {
    Write-Error 'Windows refused to set the wallpaper.'
}
