# Stops and removes the start task and the files it used. Does nothing when they are gone.
param(
    [Parameter(Mandatory)] [string] $TaskName
)

$ErrorActionPreference = 'Stop'

$existing = Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
if ($existing) {
    Stop-ScheduledTask -TaskName $TaskName
    Unregister-ScheduledTask -TaskName $TaskName -Confirm:$false
}

$folder = Join-Path $env:LOCALAPPDATA 'jdesk'
foreach ($name in 'start-wsl.ps1', 'start-wsl.log') {
    $file = Join-Path $folder $name
    if (Test-Path -LiteralPath $file) {
        Remove-Item -LiteralPath $file
    }
}
if ((Test-Path -LiteralPath $folder) -and -not (Get-ChildItem -LiteralPath $folder -Force)) {
    Remove-Item -LiteralPath $folder
}
