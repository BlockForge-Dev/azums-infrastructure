param([long]$ReviewedWindowHandle=524942,[switch]$ClearApprovedDraft)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System; using System.Runtime.InteropServices;
public class AzumsDeviceSurface {
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int n);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] public static extern void mouse_event(uint flags,uint dx,uint dy,uint data,UIntPtr extra);
}
'@
$walletHandle=[IntPtr]$ReviewedWindowHandle
$walletRoot=[System.Windows.Automation.AutomationElement]::FromHandle($walletHandle)
if($walletRoot.Current.ProcessId -ne 12132 -or $walletRoot.Current.ClassName -ne 'Chrome_WidgetWin_1'){throw 'Reviewed provider window unavailable'}
$walletBar=$walletRoot.FindFirst([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,'Address and search bar')))
$walletAddress=$walletBar.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value
if($walletAddress -notin @('https://app.turnkey.com/users','app.turnkey.com/users')){throw 'Exact provider origin/path unavailable'}
[void][AzumsDeviceSurface]::ShowWindow($walletHandle,9)
[void][AzumsDeviceSurface]::SetForegroundWindow($walletHandle)
if([AzumsDeviceSurface]::GetForegroundWindow() -ne $walletHandle){throw 'Provider window not foreground; no input'}
$walletPrompt=$walletRoot.FindFirst([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,'Console prompt')))
if(-not $walletPrompt){
 [System.Windows.Forms.SendKeys]::SendWait('^+j')
 $walletSurfaceDeadline=[DateTime]::UtcNow.AddSeconds(10)
 do {
  Start-Sleep -Milliseconds 300
  $walletPrompt=$walletRoot.FindFirst([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,'Console prompt')))
 } while(-not $walletPrompt -and [DateTime]::UtcNow -lt $walletSurfaceDeadline)
}
$walletElements=$walletRoot.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
foreach($walletElement in $walletElements){
 if($walletElement.Current.Name -match 'allow pasting|Don.t paste code|scammed|self.XSS'){throw 'Browser paste protection active; no bypass'}
}
$walletEditors=@($walletElements | Where-Object {$_.Current.Name -eq 'Console prompt' -and $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Edit})
if($walletEditors.Count -ne 1){throw 'Unique normal console editor unavailable'}
$walletValue=$null
if(-not $walletEditors[0].TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern,[ref]$walletValue) -or $walletValue.Current.IsReadOnly){throw 'Normal editor unavailable'}
$walletPoint=$walletEditors[0].GetClickablePoint()
if(-not $walletEditors[0].Current.BoundingRectangle.Contains($walletPoint) -or [AzumsDeviceSurface]::GetForegroundWindow() -ne $walletHandle){throw 'Exact console click unavailable'}
[void][AzumsDeviceSurface]::SetCursorPos([int]$walletPoint.X,[int]$walletPoint.Y)
[AzumsDeviceSurface]::mouse_event(2,0,0,0,[UIntPtr]::Zero)
[AzumsDeviceSurface]::mouse_event(4,0,0,0,[UIntPtr]::Zero)
Start-Sleep -Milliseconds 100
if([System.Windows.Automation.AutomationElement]::FocusedElement.Current.Name -ne 'Console prompt'){throw 'Exact console focus unavailable'}
$walletHadDraft=[bool]$walletValue.Current.Value.Trim()
if($walletHadDraft){
 if(-not $ClearApprovedDraft -or $ReviewedWindowHandle -ne 57412282){throw 'Existing console input retained; no overwrite'}
 # User explicitly answered "Yes, clear the unexecuted draft" on 23 November.
 # Clear only the normal console input, never execute or export its contents.
 [System.Windows.Forms.SendKeys]::SendWait('^a{BACKSPACE}')
 Start-Sleep -Milliseconds 200
 if($walletValue.Current.Value.Trim()){throw 'Approved draft could not be cleared; no execution'}
}
$walletProbe="location.origin==='https://app.turnkey.com'&&window.top===window?'AZUMS_FINALIZATION_TOP_ORIGIN_READY':'AZUMS_FINALIZATION_WRONG_CONTEXT'"
$walletEditors[0].SetFocus()
if([AzumsDeviceSurface]::GetForegroundWindow() -ne $walletHandle){throw 'Provider foreground changed'}
[System.Windows.Forms.Clipboard]::SetText($walletProbe)
[System.Windows.Forms.SendKeys]::SendWait('^v')
Start-Sleep -Milliseconds 200
$walletElements=$walletRoot.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
foreach($walletElement in $walletElements){if($walletElement.Current.Name -match 'allow pasting|Don.t paste code|scammed|self.XSS'){throw 'Browser paste protection active; no bypass'}}
if($walletValue.Current.Value.Trim() -ne $walletProbe){throw 'Probe readback mismatch; no execution'}
[System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
Start-Sleep -Milliseconds 400
$walletElements=$walletRoot.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
$walletReady=@($walletElements | Where-Object {$_.Current.Name -match '^.?AZUMS_FINALIZATION_TOP_ORIGIN_READY.?$'})
if(-not $walletReady.Count){throw 'Correct top-level context not established'}
[ordered]@{status='PASS_NORMAL_PROVIDER_DEVICE_SURFACE_READY';handle=$ReviewedWindowHandle;pid=12132;origin='https://app.turnkey.com';approved_unexecuted_draft_cleared=($walletHadDraft -and [bool]$ClearApprovedDraft);provider_requests=0;create_requested=$false;credential_values_read=$false;security_bypassed=$false;observed_utc=[DateTime]::UtcNow.ToString('o')} | ConvertTo-Json -Compress
