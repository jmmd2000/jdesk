# Keeps the WSL distro running from sign-in until sign-out, and starts it again when it stops.
# The Windows start task runs this. `jdesk hold` starts the helper and stays running,
# so wsl.exe returns only when the distro or that session has stopped.
param(
    [Parameter(Mandatory)] [string] $Distribution,
    [Parameter(Mandatory)] [string] $Program
)

$PauseSeconds = 10
$LogLimitBytes = 1MB
$log = Join-Path $PSScriptRoot 'start-wsl.log'

function Write-Log([string] $Message) {
    if ((Test-Path -LiteralPath $log) -and (Get-Item -LiteralPath $log).Length -gt $LogLimitBytes) {
        Remove-Item -LiteralPath $log
    }
    $time = Get-Date -Format 'yyyy-MM-dd HH:mm:ss'
    Add-Content -LiteralPath $log -Value "$time $Message"
}

while ($true) {
    Write-Log "starting $Distribution"
    & "$env:SystemRoot\System32\wsl.exe" --distribution $Distribution --exec $Program hold
    Write-Log "$Distribution stopped with exit code $LASTEXITCODE. Starting it again in $PauseSeconds seconds"
    Start-Sleep -Seconds $PauseSeconds
}
