# Prints `same` when the backup folder and the WSL distro's own disk file are on one physical disk, and `different`
# when they are not. Fails when Windows can't tell, as for a network drive.
param(
    [Parameter(Mandatory)] [string] $Distribution,
    [Parameter(Mandatory)] [string] $Folder
)

$ErrorActionPreference = 'Stop'

function Get-DiskNumber([string] $Path) {
    if ($Path -notmatch '^(\\\\\?\\)?([A-Za-z]):') {
        throw "$Path is not on a drive"
    }
    (Get-Partition -DriveLetter $Matches[2]).DiskNumber
}

$registered = Get-ChildItem -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Lxss' |
    ForEach-Object { Get-ItemProperty -LiteralPath $_.PSPath } |
    Where-Object { $_.PSObject.Properties['DistributionName'] -and $_.DistributionName -eq $Distribution }
if (-not $registered) {
    throw "$Distribution is not a registered distro"
}

if ((Get-DiskNumber $registered.BasePath) -eq (Get-DiskNumber $Folder)) { 'same' } else { 'different' }
