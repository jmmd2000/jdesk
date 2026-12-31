# Deletes the files the start task used. Does nothing when they are gone.
# Run it after remove-start-task.ps1 and once `jdesk hold` has been told to end. The log stays open until then,
# which can take a few seconds, and Windows does not delete an open file.
$ErrorActionPreference = 'Stop'

$MostTries = 30

$folder = Join-Path $env:LOCALAPPDATA 'jdesk'
foreach ($name in 'start-wsl.js', 'start-wsl.log') {
    $file = Join-Path $folder $name
    for ($try = 1; Test-Path -LiteralPath $file; $try++) {
        try {
            Remove-Item -LiteralPath $file
        } catch {
            if ($try -ge $MostTries) { throw }
            Start-Sleep -Seconds 1
        }
    }
}
if ((Test-Path -LiteralPath $folder) -and -not (Get-ChildItem -LiteralPath $folder -Force)) {
    Remove-Item -LiteralPath $folder
}
