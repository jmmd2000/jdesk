# Registers jdesk as an app that shows alerts, so they carry its name and icon. Running it again replaces both.
param(
    [Parameter(Mandatory)] [string] $AppID
)

$ErrorActionPreference = 'Stop'

$folder = Join-Path $env:LOCALAPPDATA 'jdesk'
New-Item -ItemType Directory -Path $folder -Force | Out-Null
$icon = Join-Path $folder 'alert-icon.png'
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'alert-icon.png') -Destination $icon -Force

$key = Join-Path 'HKCU:\Software\Classes\AppUserModelId' $AppID
New-Item -Path $key -Force | Out-Null
New-ItemProperty -LiteralPath $key -Name 'DisplayName' -Value 'jdesk' -PropertyType String -Force | Out-Null
New-ItemProperty -LiteralPath $key -Name 'IconUri' -Value $icon -PropertyType String -Force | Out-Null
