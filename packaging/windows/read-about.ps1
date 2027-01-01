# Prints what a report says of the Windows side, as JSON: the versions of Windows, WSL and jdesk's window, and the ends of the
# logs that are there. It also has the free space of the drive that holds the WSL distro's disk file, which the distro can't see
# itself. Its input is the name of the distro. It changes nothing.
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

$free = try {
    $name = [Console]::In.ReadToEnd().Trim()
    $distro = Get-ChildItem -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Lxss' |
        ForEach-Object { Get-ItemProperty -LiteralPath $_.PSPath } |
        Where-Object { $_.PSObject.Properties['DistributionName'] -and $_.DistributionName -eq $name }
    [IO.DriveInfo]::new(($distro.BasePath -replace '^\\\\\?\\', '').Substring(0, 1)).AvailableFreeSpace
} catch { $null }

@{
    windows = "$($system.DisplayVersion), build $($system.CurrentBuild).$($system.UBR)"
    wsl = "$wsl"
    window = "$window"
    disk_free_bytes = $free
    window_log = Read-End (Join-Path $env:LOCALAPPDATA 'dev.jdesk.desktop\logs') @('window.log.1', 'window.log')
    start_log = Read-End (Join-Path $env:LOCALAPPDATA 'jdesk') @('start-wsl.log')
} | ConvertTo-Json -Compress
