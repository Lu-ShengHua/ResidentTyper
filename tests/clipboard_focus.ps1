param([ValidateSet('win7','win10')][string]$Variant='win10')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class FocusTestNative {
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr window, int id);
 [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr window, uint message, IntPtr wp, IntPtr lp);
 [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr window, uint message, IntPtr wp, IntPtr lp);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, IntPtr process);
 [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
 [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint from, uint to, bool attach);
 public static void Activate(IntPtr window) {
   uint current=GetCurrentThreadId(), other=GetWindowThreadProcessId(GetForegroundWindow(),IntPtr.Zero);
   bool attached=AttachThreadInput(current,other,true);
   SetForegroundWindow(window);
   if(attached) AttachThreadInput(current,other,false);
 }
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr window, System.Text.StringBuilder text, int length);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern bool SetWindowTextW(IntPtr window, string text);
 [DllImport("user32.dll", EntryPoint="SendMessageW", CharSet=CharSet.Unicode)] public static extern IntPtr SetEditText(IntPtr window, uint message, IntPtr wp, string text);
 [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
}
'@
function Pump([int]$milliseconds) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    while ($watch.ElapsedMilliseconds -lt $milliseconds) {
        [Windows.Forms.Application]::DoEvents()
        Start-Sleep -Milliseconds 10
    }
}

$projectRoot = Split-Path -Parent $PSScriptRoot
$testDir = Join-Path $projectRoot "target/focus-test-$Variant"
New-Item -ItemType Directory -Force $testDir | Out-Null
$sourceExe = if ($Variant -eq 'win7') { "$projectRoot/target_win7_msvc/x86_64-pc-windows-msvc/release/resident_typer_demo.exe" } else { "$projectRoot/target_v156_msvc/release/resident_typer_demo.exe" }
Copy-Item -LiteralPath $sourceExe -Destination $testDir -Force
Copy-Item -LiteralPath "$projectRoot/可修改文本" -Destination $testDir -Recurse -Force
[IO.File]::WriteAllText("$testDir/settings.txt", "clipboard_auto=1`nskip_reminder=1`ndock_enabled=0`ninput_start_delay_ms=1000`nwindow_x=100`nwindow_y=100`nwindow_w=326`nwindow_h=800`n")
$previousClipboard = [Windows.Forms.Clipboard]::GetDataObject()
$savedClipboard = New-Object Windows.Forms.DataObject
if ($previousClipboard) {
    foreach ($format in $previousClipboard.GetFormats($false)) {
        $savedClipboard.SetData($format,$false,$previousClipboard.GetData($format,$false))
    }
}
$testProcess = $null
$testForm = New-Object Windows.Forms.Form
$testBox = New-Object Windows.Forms.TextBox
$testBox.Width = 300
$testForm.Controls.Add($testBox)
function TriggerClipboard {
    [FocusTestNative]::keybd_event(0x11,0,0,[UIntPtr]::Zero)
    [FocusTestNative]::keybd_event(0x12,0,0,[UIntPtr]::Zero)
    [FocusTestNative]::keybd_event(0x56,0,0,[UIntPtr]::Zero)
    Pump 100
    [FocusTestNative]::keybd_event(0x56,0,2,[UIntPtr]::Zero)
    [FocusTestNative]::keybd_event(0x12,0,2,[UIntPtr]::Zero)
    [FocusTestNative]::keybd_event(0x11,0,2,[UIntPtr]::Zero)
}
try {
    [Windows.Forms.Clipboard]::SetText('测试')
    $testProcess = Start-Process "$testDir/resident_typer_demo.exe" -WindowStyle Hidden -PassThru
    Pump 1500
    $testProcess.Refresh()
    $window = $testProcess.MainWindowHandle
    if ($window -eq [IntPtr]::Zero) { throw 'App window missing' }
    $testForm.Show()
    [FocusTestNative]::Activate($testForm.Handle)
    [void]$testBox.Focus()
    $testBox.Text='前后'
    $testBox.SelectionStart=1
    Pump 100
    TriggerClipboard
    Pump 200
    if ($testBox.Text -ne '前后') { throw 'Configured delay was ignored' }
    [FocusTestNative]::Activate($window)
    Pump 1400
    if ($testBox.Text -ne '前测试后') { throw "Focus/caret restore failed: $($testBox.Text)" }
    [FocusTestNative]::Activate($testForm.Handle)
    [void]$testBox.Focus()
    TriggerClipboard
    Pump 100
    [void][FocusTestNative]::PostMessageW($window,0x111,[IntPtr]106,[IntPtr]0)
    Pump 1400
    if ($testBox.Text -ne '前测试后') { throw 'Delay cancellation failed' }
    [FocusTestNative]::Activate($testForm.Handle)
    [void]$testBox.Focus()
    TriggerClipboard
    $testBox.Dispose()
    Pump 1400
    $statusText=[Text.StringBuilder]::new(256)
    [void][FocusTestNative]::GetWindowTextW([FocusTestNative]::GetDlgItem($window,202),$statusText,256)
    if (!$statusText.ToString().Contains('无法恢复')) { throw "Missing target was not rejected: $statusText" }
    "PASS ($Variant): configurable delay, child focus/caret restore, cancellation, destroyed target"
} finally {
    foreach ($key in @(0x56,0x12,0x11)) { [FocusTestNative]::keybd_event($key,0,2,[UIntPtr]::Zero) }
    if ($testProcess -and !$testProcess.HasExited) {
        [void][FocusTestNative]::PostMessageW($testProcess.MainWindowHandle,0x10,[IntPtr]0,[IntPtr]0)
        [void]$testProcess.WaitForExit(2000)
    }
    $testForm.Dispose()
    [Windows.Forms.Clipboard]::SetDataObject($savedClipboard,$true)
}
