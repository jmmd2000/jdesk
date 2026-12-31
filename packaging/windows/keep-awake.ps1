# Keeps Windows from going to sleep by itself for as long as this script runs. The screen may still turn off.
# It ends when its input closes, and also after a minute with no line, so it can't outlive the helper.
# The helper passes this file to powershell.exe as one argument, so it may hold no double quote.
$ErrorActionPreference = 'Stop'

$LongestSilence = 60 * 1000
# ES_CONTINUOUS, alone and with ES_SYSTEM_REQUIRED. PowerShell reads their usual hexadecimal form as negative numbers.
$Usual = [uint32] 2147483648
$Awake = [uint32] 2147483649

# C# needs double quotes around the library's name.
$declaration = '[DllImport({0}kernel32.dll{0})] public static extern uint SetThreadExecutionState(uint state);' -f [char] 34
$power = Add-Type -Namespace jdesk -Name Power -MemberDefinition $declaration -PassThru

if ($power::SetThreadExecutionState($Awake) -eq 0) {
    exit 1
}
try {
    # [Console]::In would wait for a line with no limit, also when it is asked not to.
    $reader = New-Object System.IO.StreamReader ([Console]::OpenStandardInput())
    do {
        $line = $reader.ReadLineAsync()
        $hasCome = $line.Wait($LongestSilence)
    } while ($hasCome -and $null -ne $line.Result)
} finally {
    $power::SetThreadExecutionState($Usual) | Out-Null
}
# Ends the process also while a read still waits.
[Environment]::Exit(0)
