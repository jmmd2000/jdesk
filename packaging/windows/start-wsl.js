// Keeps the WSL distro running from sign-in until sign-out, and starts it again when it stops.
// The Windows start task runs this with wscript.exe, which has no window. Its arguments are the distro and the
// program. `jdesk hold` starts the helper and stays running, so wsl.exe returns only when the distro or that
// session has stopped.
//
// This is JScript, which is JavaScript as it was in 1999. It has no `let`, no arrow functions and no trailing commas.

var PAUSE_MILLISECONDS = 10 * 1000;
var LOG_LIMIT_BYTES = 1024 * 1024;
// The window style of `Run` that hides the program's window. Windows then opens no terminal app for it either.
var HIDDEN = 0;
var APPEND = 8;

var shell = WScript.CreateObject("WScript.Shell");
var files = WScript.CreateObject("Scripting.FileSystemObject");
var distribution = WScript.Arguments.Item(0);
var program = WScript.Arguments.Item(1);
var folder = files.GetParentFolderName(WScript.ScriptFullName);
var log = files.BuildPath(folder, "start-wsl.log");

function twoDigits(number) {
  return number < 10 ? "0" + number : String(number);
}

function timeNow() {
  var now = new Date();
  var date = [now.getFullYear(), twoDigits(now.getMonth() + 1), twoDigits(now.getDate())];
  var time = [twoDigits(now.getHours()), twoDigits(now.getMinutes()), twoDigits(now.getSeconds())];
  return date.join("-") + " " + time.join(":");
}

function writeLog(message) {
  try {
    if (files.FileExists(log) && files.GetFile(log).Size > LOG_LIMIT_BYTES) {
      files.DeleteFile(log);
    }
    var file = files.OpenTextFile(log, APPEND, true);
    file.WriteLine(timeNow() + " " + message);
    file.Close();
  } catch (error) {
    // Another program may have the log open. A line that can't be written must not end the loop.
  }
}

function quoted(text) {
  return '"' + text + '"';
}

var wsl = quoted("%SystemRoot%\\System32\\wsl.exe");
// wsl.exe takes quotes as a part of the name and then finds no such distro. The install checks that the name needs none.
var hold = wsl + " --distribution " + distribution + " --exec " + quoted(program) + " hold";
// cmd.exe adds what is printed, errors too, to the log. With /s it takes off only the outer quotes.
// WSL_UTF8 makes wsl.exe print its own messages in UTF-8, not UTF-16.
var holdWithLog = "set WSL_UTF8=1&& " + hold + " >> " + quoted(log) + " 2>&1";
var command = quoted("%SystemRoot%\\System32\\cmd.exe") + " /d /s /c " + quoted(holdWithLog);

while (true) {
  writeLog("starting " + distribution);
  var exitCode = shell.Run(command, HIDDEN, true);
  writeLog(distribution + " stopped with exit code " + exitCode + ". Starting it again in 10 seconds");
  WScript.Sleep(PAUSE_MILLISECONDS);
}
