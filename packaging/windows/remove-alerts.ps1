# Takes jdesk off the apps that show alerts, and deletes the icon. Does nothing when they are gone.
$ErrorActionPreference = 'Stop'

$folder = Join-Path $env:LOCALAPPDATA 'jdesk'
$icon = Join-Path $folder 'alert-icon.png'
foreach ($path in 'HKCU:\Software\Classes\AppUserModelId\dev.jdesk.helper', $icon) {
    if (Test-Path -LiteralPath $path) {
        Remove-Item -LiteralPath $path
    }
}
if ((Test-Path -LiteralPath $folder) -and -not (Get-ChildItem -LiteralPath $folder -Force)) {
    Remove-Item -LiteralPath $folder
}
