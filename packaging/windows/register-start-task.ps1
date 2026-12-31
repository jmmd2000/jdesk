# Registers the task that runs start-wsl.ps1 at sign-in, and starts it now.
# Running it again replaces the task and the script.
param(
    [Parameter(Mandatory)] [string] $TaskName,
    [Parameter(Mandatory)] [string] $Distribution,
    [Parameter(Mandatory)] [string] $Program
)

$ErrorActionPreference = 'Stop'

$existing = Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
if ($existing) {
    Stop-ScheduledTask -TaskName $TaskName
}

# The task needs a copy on the Windows side. The original is inside WSL, which is not running yet at sign-in.
$folder = Join-Path $env:LOCALAPPDATA 'jdesk'
New-Item -ItemType Directory -Path $folder -Force | Out-Null
$script = Join-Path $folder 'start-wsl.ps1'
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'start-wsl.ps1') -Destination $script -Force

$account = [System.Security.Principal.WindowsIdentity]::GetCurrent().Name
$powershell = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
$arguments = "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$script`" -Distribution `"$Distribution`" -Program `"$Program`""

$action = New-ScheduledTaskAction -Execute $powershell -Argument $arguments
$trigger = New-ScheduledTaskTrigger -AtLogOn -User $account
$principal = New-ScheduledTaskPrincipal -UserId $account -LogonType Interactive -RunLevel Limited
# Without these, Windows stops the task after three days and does not run it on battery power.
$settings = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -MultipleInstances IgnoreNew

Register-ScheduledTask -TaskName $TaskName -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Description 'Starts WSL and the jdesk helper at sign-in.' -Force | Out-Null
Start-ScheduledTask -TaskName $TaskName
