# Registers jdesk as an app that shows alerts, so they carry its name and icon. Running it again replaces both.
# It reads the icon from its input, as a PNG in base64. show-alert.ps1 has the same ID.
$ErrorActionPreference = 'Stop'

$folder = Join-Path $env:LOCALAPPDATA 'jdesk'
New-Item -ItemType Directory -Path $folder -Force | Out-Null
$icon = Join-Path $folder 'alert-icon.png'
[IO.File]::WriteAllBytes($icon, [Convert]::FromBase64String([Console]::In.ReadToEnd()))

$key = 'HKCU:\Software\Classes\AppUserModelId\dev.jdesk.helper'
New-Item -Path $key -Force | Out-Null
New-ItemProperty -LiteralPath $key -Name 'DisplayName' -Value 'jdesk' -PropertyType String -Force | Out-Null
New-ItemProperty -LiteralPath $key -Name 'IconUri' -Value $icon -PropertyType String -Force | Out-Null
