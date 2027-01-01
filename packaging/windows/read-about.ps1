# Prints what a report says of the Windows side, as JSON: the versions of Windows, WSL and jdesk's window, and the ends of the
# logs that are there. It changes nothing.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$env:WSL_UTF8 = '1'

function Read-End([string] $Folder, [string[]] $Names) {
    $lines = foreach ($name in $Names) {
        $file = Join-Path $Folder $name
        if (Test-Path -LiteralPath $file) { Get-Content -LiteralPath $file -Encoding UTF8 -Tail 1000 }
    }
    @($lines) -join "`n"
}

$system = Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
$uninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\jdesk'
$window = if (Test-Path -LiteralPath $uninstall) { (Get-ItemProperty -LiteralPath $uninstall).DisplayVersion } else { '' }
$wsl = try { @(wsl.exe --version)[0] } catch { '' }

@{
    windows = "$($system.DisplayVersion), build $($system.CurrentBuild).$($system.UBR)"
    wsl = "$wsl"
    window = "$window"
    window_log = Read-End (Join-Path $env:LOCALAPPDATA 'dev.jdesk.desktop\logs') @('window.log.1', 'window.log')
    start_log = Read-End (Join-Path $env:LOCALAPPDATA 'jdesk') @('start-wsl.log')
} | ConvertTo-Json -Compress
