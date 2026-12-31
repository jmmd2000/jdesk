# Shows one Windows alert. The alert comes as JSON on standard input, so no text of a chat is part of a command.
# Prints nothing when Windows takes the alert, and one line with the reason when it does not.
# The helper passes this file to powershell.exe as one argument, so it may hold no double quote.
$ErrorActionPreference = 'Stop'

$OwnAppID = 'dev.jdesk.helper'
# Alerts need an app that Windows knows. PowerShell stands in until make install has registered jdesk.
$PowerShellAppID = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'

try {
    $reader = New-Object System.IO.StreamReader ([Console]::OpenStandardInput())
    $alert = $reader.ReadToEnd() | ConvertFrom-Json

    [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
    [Windows.UI.Notifications.ToastNotification, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
    [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom, ContentType = WindowsRuntime] | Out-Null

    $appID = $PowerShellAppID
    if (Test-Path -LiteralPath (Join-Path 'HKCU:\Software\Classes\AppUserModelId' $OwnAppID)) {
        $appID = $OwnAppID
    }
    $link = $alert.browser_link
    # The installer of the window registers this kind of link.
    if ($alert.window_link -and (Test-Path -LiteralPath 'HKCU:\Software\Classes\jdesk\shell\open\command')) {
        $link = $alert.window_link
    }

    $document = New-Object Windows.Data.Xml.Dom.XmlDocument
    $document.LoadXml('<toast activationType=''protocol''><visual><binding template=''ToastGeneric''><text/><text/></binding></visual></toast>')
    $document.DocumentElement.SetAttribute('launch', $link)
    $texts = $document.GetElementsByTagName('text')
    $texts.Item(0).AppendChild($document.CreateTextNode($alert.title)) | Out-Null
    $texts.Item(1).AppendChild($document.CreateTextNode($alert.line)) | Out-Null

    $toast = New-Object Windows.UI.Notifications.ToastNotification $document
    $notifier = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($appID)
    $notifier.Show($toast)
} catch {
    # The message could repeat the text of the chat.
    $cause = $_.Exception.GetBaseException()
    [Console]::Out.Write('{0} 0x{1:X8}' -f $cause.GetType().Name, $cause.HResult)
    exit 1
}

# Windows drops an alert in silence when they are turned off. It may not know the setting of an app that is new to it.
try { $setting = [string] $notifier.Setting } catch { $setting = 'Enabled' }
if ($setting -ne 'Enabled') {
    [Console]::Out.Write($setting)
}
exit 0
