# Takes jdesk off the apps that show alerts, and deletes the icon. Does nothing when they are gone.
param(
    [Parameter(Mandatory)] [string] $AppID
)

$ErrorActionPreference = 'Stop'

$key = Join-Path 'HKCU:\Software\Classes\AppUserModelId' $AppID
$icon = Join-Path $env:LOCALAPPDATA 'jdesk\alert-icon.png'
foreach ($path in $key, $icon) {
    if (Test-Path -LiteralPath $path) {
        Remove-Item -LiteralPath $path
    }
}
