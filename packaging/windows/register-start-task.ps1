# Registers the task that runs start-wsl.js at sign-in, and starts it now.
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
$script = Join-Path $folder 'start-wsl.js'
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'start-wsl.js') -Destination $script -Force

$account = [System.Security.Principal.WindowsIdentity]::GetCurrent().Name
# wscript.exe has no window. PowerShell would open one first and hide it afterwards, and closing it would end the task.
# //B stops it from showing an error in a box, which would wait for a click.
$scriptHost = "$env:SystemRoot\System32\wscript.exe"
$arguments = "//B //NoLogo //E:JScript `"$script`" `"$Distribution`" `"$Program`""

$action = New-ScheduledTaskAction -Execute $scriptHost -Argument $arguments
$trigger = New-ScheduledTaskTrigger -AtLogOn -User $account
$principal = New-ScheduledTaskPrincipal -UserId $account -LogonType Interactive -RunLevel Limited
# Without these, Windows stops the task after three days and does not run it on battery power.
$settings = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -MultipleInstances IgnoreNew

Register-ScheduledTask -TaskName $TaskName -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Description 'Starts WSL and the jdesk helper at sign-in.' -Force | Out-Null
Start-ScheduledTask -TaskName $TaskName
