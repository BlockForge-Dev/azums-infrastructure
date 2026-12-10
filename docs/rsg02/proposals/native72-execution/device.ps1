param([ValidateSet('install','arm','request','capture','inspect')] [string]$Action='inspect',[long]$WindowHandle=524942)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System; using System.Runtime.InteropServices;
public class Native72Surface {
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int n);
}
'@
$caseFolder='C:\Users\hp\God\.local\rsg02\20261121T222247Z-5e023960\native-stamp-completion-local\native-create-e285f262-5e19-464c-a2d4-526b01feec1c'
$unarmed=Get-Content -LiteralPath (Join-Path $caseFolder 'unarmed-card.json') -Raw | ConvertFrom-Json
$nativeHandle=[IntPtr]$WindowHandle
$root=[System.Windows.Automation.AutomationElement]::FromHandle($nativeHandle)
if($root.Current.ProcessId -ne 12132 -or $root.Current.ClassName -ne 'Chrome_WidgetWin_1'){throw 'Reviewed provider window missing'}
$bar=$root.FindFirst([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,'Address and search bar')))
$address=$bar.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value
if($address -notmatch '^(https://)?app\.turnkey\.com(/[^?#]*)?$'){throw 'Exact permitted provider origin required'}
function Elements { $root.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition) }
function Named([string]$name) { $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,$name))) }
function VisibleForeground {
 [void][Native72Surface]::ShowWindow($nativeHandle,3)
 [void][Native72Surface]::SetForegroundWindow($nativeHandle)
 if([Native72Surface]::GetForegroundWindow() -ne $nativeHandle){throw 'Provider window must be in foreground; no input sent'}
}
if($Action -eq 'inspect') {
 $card=Named 'Azums private one-time customer wallet setup'
 $proof=@(Elements | Where-Object {$_.Current.Name -like ('*Proof: '+$unarmed.nonce+'*')})
 [ordered]@{status='READ_ONLY_DEVICE_SURFACE';handle=$WindowHandle;card_present=[bool]$card;matching_nonce_visible=($proof.Count -gt 0);provider_requests=0;native_requested=$false} | ConvertTo-Json -Compress
 exit
}
if($Action -eq 'capture') {
 $field=Named 'Encrypted one-workspace creation capsule'
 if(-not $field){throw 'Encrypted capsule is not available; no retry'}
 $value=$field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value
 if($value.Length -gt 65536){throw 'Ciphertext exceeds bound'}
 $capsule=$value | ConvertFrom-Json
 if($capsule.nonce -ne $unarmed.nonce -or $capsule.window_id -ne $unarmed.window_id){throw 'Ciphertext scope mismatch'}
 $path=Join-Path $caseFolder 'creation-capsule.json'
 $bytes=[Text.Encoding]::UTF8.GetBytes($value)
 $stream=[IO.File]::Open($path,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
 try {$stream.Write($bytes,0,$bytes.Length);$stream.Flush($true)} finally {$stream.Dispose()}
 [ordered]@{status='ENCRYPTED_CREATION_CAPSULE_CAPTURED';plaintext_native_authorization_read=$false;provider_requests=0} | ConvertTo-Json -Compress
 exit
}
VisibleForeground
if($Action -eq 'request') {
 $button=Named 'Approve one unfunded customer workspace'
 if(-not $button -or -not $button.Current.IsEnabled -or $button.Current.IsOffscreen){throw 'Armed visible creation button required'}
 $heartbeat=Get-Content -LiteralPath (Join-Path $caseFolder 'cleanup-heartbeat.json') -Raw | ConvertFrom-Json
 if($heartbeat.window_id -ne $unarmed.window_id -or $heartbeat.nonce -ne $unarmed.nonce -or [Math]::Abs([DateTimeOffset]::UtcNow.ToUnixTimeSeconds()-$heartbeat.observed_epoch) -gt 3){throw 'Independent local cleanup heartbeat required'}
 $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
 [ordered]@{status='NATIVE_TURNKEY_DEVICE_APPROVAL_REQUESTED';window_id=$unarmed.window_id;enter_pin_only_in_native_prompt=$true;provider_requests=0} | ConvertTo-Json -Compress
 exit
}
$prompt=Named 'Console prompt'
if(-not $prompt){
 [System.Windows.Forms.SendKeys]::SendWait('^+j')
 $deadline=[DateTime]::UtcNow.AddSeconds(15)
 do {Start-Sleep -Milliseconds 250;$prompt=Named 'Console prompt'} while(-not $prompt -and [DateTime]::UtcNow -lt $deadline)
}
$editors=@(Elements | Where-Object {$_.Current.Name -eq 'Console prompt' -and $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Edit})
if($editors.Count -ne 1){throw 'One normal console editor required'}
foreach($element in (Elements)){if($element.Current.Name -match 'allow pasting|Don.t paste code|self.XSS'){throw 'Browser paste protection active; no bypass'}}
$pattern=$editors[0].GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
if($pattern.Current.Value.Trim()){throw 'Existing unexecuted draft retained; no overwrite'}
$filename=if($Action -eq 'install'){'install-unarmed.js'}else{'arm.js'}
$script=[IO.File]::ReadAllText((Join-Path $caseFolder $filename))
if($script.Contains("`n")){throw 'Only the AST-checked single-line source may be entered'}
$marker=Join-Path $caseFolder ($Action+'-console-once.json')
if(Test-Path -LiteralPath $marker){throw 'This console action was already consumed; inspect without retry'}
$editors[0].SetFocus()
VisibleForeground
$pattern.SetValue($script)
Start-Sleep -Milliseconds 300
if($pattern.Current.Value -ne $script){throw 'Full normal-editor readback mismatch; no execution'}
if([System.Windows.Automation.AutomationElement]::FocusedElement.Current.Name -ne 'Console prompt'){throw 'Normal console editor lost focus'}
$record=@{action=$Action;script_sha256=(Get-FileHash -LiteralPath (Join-Path $caseFolder $filename) -Algorithm SHA256).Hash.ToLower();window_id=$unarmed.window_id;entered_utc=[DateTime]::UtcNow.ToString('o')}
$record | ConvertTo-Json | Set-Content -LiteralPath $marker -Encoding UTF8
[System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
Start-Sleep -Milliseconds 700
[ordered]@{status='REVIEWED_DEVICE_CARD_SCRIPT_EXECUTED';action=$Action;window_id=$unarmed.window_id;native_requested=$false;provider_requests=0} | ConvertTo-Json -Compress
