# Prints how the start task is: Running, Ready, Disabled or Queued. Prints nothing when there is no task.
param(
    [Parameter(Mandatory)] [string] $TaskName
)

$ErrorActionPreference = 'Stop'

$existing = Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
if ($existing) {
    [Console]::Out.Write([string] $existing.State)
}
