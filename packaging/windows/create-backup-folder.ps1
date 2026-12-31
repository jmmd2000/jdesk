# Creates the backup folder and lets only the current Windows account open it.
param(
    [Parameter(Mandatory)] [string] $Folder
)

$ErrorActionPreference = 'Stop'

[System.IO.Directory]::CreateDirectory($Folder) | Out-Null

$account = [System.Security.Principal.WindowsIdentity]::GetCurrent().User
$inherit = [System.Security.AccessControl.InheritanceFlags] 'ContainerInherit, ObjectInherit'
$rule = New-Object System.Security.AccessControl.FileSystemAccessRule($account, 'FullControl', $inherit, 'None', 'Allow')

# A new, empty list of permissions replaces the old one. The first argument stops the folder inheriting
# from the drive, and the second drops what it had inherited.
$permissions = New-Object System.Security.AccessControl.DirectorySecurity
$permissions.SetAccessRuleProtection($true, $false)
$permissions.AddAccessRule($rule)
[System.IO.Directory]::SetAccessControl($Folder, $permissions)
