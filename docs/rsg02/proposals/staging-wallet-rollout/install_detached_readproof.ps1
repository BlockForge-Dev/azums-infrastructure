param([long]$ReviewedWindowHandle=57412282)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;using System.Runtime.InteropServices;
public class AzumsDetachedReadSurface {
 [DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int n);
}
'@
$walletBase=(Resolve-Path 'C:/Users/hp/God/.local/rsg02/20261121T222247Z-5e023960/accepted-passkey-finalization-local').Path
$walletPointer=Get-Content (Join-Path $walletBase 'current-detached-readproof.json') -Raw|ConvertFrom-Json
$walletFolder=(Resolve-Path (Join-Path 'C:/Users/hp/God' $walletPointer.folder)).Path
if(-not $walletFolder.StartsWith($walletBase+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Wrong private proof folder'}
if((Get-FileHash (Join-Path $walletFolder 'scope.json') -Algorithm SHA256).Hash.ToLower() -ne $walletPointer.scope_sha256){throw 'Frozen scope changed'}
$walletScope=Get-Content (Join-Path $walletFolder 'scope.json') -Raw|ConvertFrom-Json
if($walletScope.status -ne 'PREPARED_READ_ONLY_ENCRYPTED_NATIVE_HANDOFF' -or $walletScope.prepared_without_timer -ne $true -or $walletScope.wallet_creation -ne $false -or $walletScope.browser_network_requests -ne 0 -or $walletScope.maximum_provider_queries -ne 1 -or $walletScope.semantic_ast_equal -ne $true){throw 'Exact unarmed read-only scope required'}
$walletSourcePath=Join-Path $walletFolder 'prepared-source.js'
if((Get-FileHash $walletSourcePath -Algorithm SHA256).Hash.ToLower() -ne $walletScope.prepared_source_sha256){throw 'Frozen source changed'}
$walletSource=[IO.File]::ReadAllText($walletSourcePath).Trim()
if($walletSource.Length -gt 16384 -or $walletSource -match 'fetch\s*\(|/submit/'){throw 'Browser network and financial requests prohibited'}
if(Test-Path (Join-Path $walletFolder 'installed-once.json')){throw 'Already installed; inspect original result'}
$walletHandle=[IntPtr]$ReviewedWindowHandle
$walletRoot=[System.Windows.Automation.AutomationElement]::FromHandle($walletHandle)
if($ReviewedWindowHandle -ne 57412282 -or $walletRoot.Current.ProcessId -ne 12132){throw 'Exact reviewed Chrome required'}
$walletBar=$walletRoot.FindFirst([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,'Address and search bar')))
$walletAddress=$walletBar.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value
if($walletAddress -notmatch '^(https://)?(app|api)\.turnkey\.com(/|$)'){throw 'Wrong provider origin'}
[void][AzumsDetachedReadSurface]::ShowWindow($walletHandle,3)
[void][AzumsDetachedReadSurface]::SetForegroundWindow($walletHandle)
if([AzumsDetachedReadSurface]::GetForegroundWindow() -ne $walletHandle){throw 'Chrome not foreground; no input'}
# A normal same-origin navigation removes only the previous private card and
# cancels its expired native request; browser sessionStorage/history is retained.
if($true){
 $walletBar.SetFocus();$walletBar.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue('https://app.turnkey.com/users')
 if($walletBar.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value -ne 'https://app.turnkey.com/users'){throw 'Address readback failed'}
 [System.Windows.Forms.SendKeys]::SendWait('{ENTER}');Start-Sleep -Seconds 2
}
if($walletBar.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value -notin @('app.turnkey.com/users','https://app.turnkey.com/users')){throw 'Exact app origin/path required'}
$walletPrompt=$walletRoot.FindFirst([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,'Console prompt')))
if(-not $walletPrompt){[System.Windows.Forms.SendKeys]::SendWait('^+j')}
$walletEditorDeadline=[DateTime]::UtcNow.AddSeconds(15)
do{$walletPrompt=$walletRoot.FindFirst([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,'Console prompt')));if(-not $walletPrompt){Start-Sleep -Milliseconds 100}}while(-not $walletPrompt -and [DateTime]::UtcNow -lt $walletEditorDeadline)
if(-not $walletPrompt){throw 'Normal console unavailable'}
$walletValue=$walletPrompt.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
$walletExisting=$walletValue.Current.Value.Trim()
if($walletExisting -and $walletExisting -cne $walletSource){throw 'Existing draft retained; no overwrite'}
$walletNodes=$walletRoot.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
foreach($walletNode in $walletNodes){if($walletNode.Current.Name -match 'allow pasting|Don.t paste code|scammed|self.XSS'){throw 'Browser protection active; no bypass'}}
$walletPrompt.SetFocus()
if([System.Windows.Automation.AutomationElement]::FocusedElement.Current.Name -ne 'Console prompt'){throw 'Exact normal editor focus required'}
if(-not $walletExisting){$walletValue.SetValue($walletSource);$walletValueDeadline=[DateTime]::UtcNow.AddSeconds(5);do{Start-Sleep -Milliseconds 100}while($walletValue.Current.Value.Trim() -cne $walletSource -and [DateTime]::UtcNow -lt $walletValueDeadline)}
if($walletValue.Current.Value.Trim() -cne $walletSource){throw 'Full frozen source mismatch; no execution'}
if([AzumsDetachedReadSurface]::GetForegroundWindow() -ne $walletHandle){throw 'Focus changed; no execution'}
$walletStream=[IO.File]::Open((Join-Path $walletFolder 'installed-once.json'),[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
try{$walletBytes=[Text.Encoding]::UTF8.GetBytes((@{source_sha256=$walletScope.prepared_source_sha256;at_utc=[DateTime]::UtcNow.ToString('o');browser_requests=0;native_prompt_requested=$false;timer_started=$false}|ConvertTo-Json -Compress));$walletStream.Write($walletBytes,0,$walletBytes.Length);$walletStream.Flush($true)}finally{$walletStream.Dispose()}
[System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
@{read_only_private_card_installed=$true;browser_network_requests=0;native_prompt_requested=$false;wallet_creation=$false}|ConvertTo-Json -Compress
