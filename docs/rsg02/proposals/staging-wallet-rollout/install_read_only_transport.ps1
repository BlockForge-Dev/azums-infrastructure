param([long]$ReviewedWindowHandle=57412282)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;using System.Runtime.InteropServices;
public class AzumsReadOnlySurface {
 [DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int n);
 [DllImport("user32.dll")]public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")]public static extern void mouse_event(uint f,uint x,uint y,uint d,UIntPtr e);
}
'@
$walletBase=(Resolve-Path 'C:/Users/hp/God/.local/rsg02/20261121T222247Z-5e023960/accepted-passkey-finalization-local').Path
$walletPointer=Get-Content (Join-Path $walletBase 'current-read-only-transport-proof.json') -Raw | ConvertFrom-Json
$walletFolder=(Resolve-Path (Join-Path 'C:/Users/hp/God' $walletPointer.folder)).Path
if(-not $walletFolder.StartsWith($walletBase+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Wrong private folder'}
$walletScopePath=Join-Path $walletFolder 'scope.json'
if((Get-FileHash $walletScopePath -Algorithm SHA256).Hash.ToLower() -ne $walletPointer.scope_sha256){throw 'Frozen scope changed'}
$walletScope=Get-Content $walletScopePath -Raw|ConvertFrom-Json
if($walletScope.status -ne 'PREPARED_READ_ONLY_NATIVE_TRANSPORT_PROOF' -or $walletScope.origin -ne 'https://api.turnkey.com' -or $walletScope.wallet_creation -ne $false -or $walletScope.provider_policy_changes -ne $false -or $walletScope.provider_queries_max -ne 2){throw 'Exact read-only scope required'}
$walletSourcePath=Join-Path $walletFolder 'read-only-source.js'
if(Test-Path (Join-Path $walletFolder 'compact-scope.json')){
 $walletCompact=Get-Content (Join-Path $walletFolder 'compact-scope.json') -Raw|ConvertFrom-Json
 if($walletCompact.original_source_sha256 -ne $walletScope.source_sha256 -or $walletCompact.semantic_ast_equal -ne $true -or $walletCompact.one_line -ne $true -or $walletCompact.compact_tests -ne 10){throw 'Tested AST-equivalent compact source required'}
 if((Get-FileHash (Join-Path $walletFolder 'compact-tests.log') -Algorithm SHA256).Hash.ToLower() -ne $walletCompact.compact_tests_sha256){throw 'Compact test evidence changed'}
 $walletSourcePath=Join-Path $walletFolder 'read-only-source-compact.js'
 $walletScope=$walletCompact
}
if((Get-FileHash $walletSourcePath -Algorithm SHA256).Hash.ToLower() -ne $walletScope.source_sha256){throw 'Frozen source changed'}
$walletSource=[IO.File]::ReadAllText($walletSourcePath).Replace("`r`n","`n").Trim()
if($walletSource.Length -gt 16384 -or $walletSource -match 'submit/create|create_sub_organization|create_polic'){throw 'Read-only source only'}
if(Test-Path (Join-Path $walletFolder 'installed-once.json')){throw 'Original proof already installed; inspect without retry'}
$walletHandle=[IntPtr]$ReviewedWindowHandle
$walletRoot=[System.Windows.Automation.AutomationElement]::FromHandle($walletHandle)
if($ReviewedWindowHandle -ne 57412282 -or $walletRoot.Current.ProcessId -ne 12132 -or $walletRoot.Current.ClassName -ne 'Chrome_WidgetWin_1'){throw 'Exact normal provider window required'}
$walletBar=$walletRoot.FindFirst([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,'Address and search bar')))
$walletAddress=$walletBar.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value
if($walletAddress -notmatch '^(https://)?(app|api)\.turnkey\.com(/|$)'){throw 'Wrong provider origin'}
[void][AzumsReadOnlySurface]::ShowWindow($walletHandle,9)
[void][AzumsReadOnlySurface]::SetForegroundWindow($walletHandle)
if([AzumsReadOnlySurface]::GetForegroundWindow() -ne $walletHandle){throw 'Provider window not foreground; no input'}
if($walletAddress -notmatch '^(https://)?api\.turnkey\.com(/|$)'){
 $walletBar.SetFocus()
 Start-Sleep -Milliseconds 100
 if([System.Windows.Automation.AutomationElement]::FocusedElement.Current.Name -ne 'Address and search bar'){throw 'Exact address-bar focus required'}
 $walletBar.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue('https://api.turnkey.com/')
 Start-Sleep -Milliseconds 200
 if($walletBar.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value -ne 'https://api.turnkey.com/'){throw 'Address readback mismatch; no navigation'}
 [System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
 Start-Sleep -Seconds 2
}
$walletAddress=$walletBar.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value
if($walletAddress -notin @('https://api.turnkey.com','api.turnkey.com','https://api.turnkey.com/','api.turnkey.com/')){throw 'Exact API origin required'}
$walletPrompt=$walletRoot.FindFirst([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,'Console prompt')))
if(-not $walletPrompt){[System.Windows.Forms.SendKeys]::SendWait('^+j');Start-Sleep -Seconds 1}
$walletPrompt=$walletRoot.FindFirst([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,'Console prompt')))
if(-not $walletPrompt){throw 'Normal console unavailable'}
$walletValue=$walletPrompt.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
if($walletValue.Current.Value.Trim()){throw 'Existing draft retained; do not overwrite'}
$walletNodes=$walletRoot.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
foreach($walletNode in $walletNodes){if($walletNode.Current.Name -match 'allow pasting|Don.t paste code|scammed|self.XSS'){throw 'Browser protection active; no bypass'}}
$walletPoint=$walletPrompt.GetClickablePoint()
[void][AzumsReadOnlySurface]::SetCursorPos([int]$walletPoint.X,[int]$walletPoint.Y)
[AzumsReadOnlySurface]::mouse_event(2,0,0,0,[UIntPtr]::Zero)
[AzumsReadOnlySurface]::mouse_event(4,0,0,0,[UIntPtr]::Zero)
Start-Sleep -Milliseconds 100
if([System.Windows.Automation.AutomationElement]::FocusedElement.Current.Name -ne 'Console prompt' -or [AzumsReadOnlySurface]::GetForegroundWindow() -ne $walletHandle){throw 'Exact editor focus required'}
$walletValue.SetValue($walletSource)
Start-Sleep -Milliseconds 200
$walletActual=$walletValue.Current.Value.Replace("`r`n","`n").Trim()
if($walletActual -cne $walletSource){throw 'Full frozen read-only source mismatch; no execution'}
[System.Windows.Forms.SendKeys]::SendWait('^{END}')
if([AzumsReadOnlySurface]::GetForegroundWindow() -ne $walletHandle){throw 'Foreground changed; no execution'}
$walletMarker=Join-Path $walletFolder 'installed-once.json'
$walletStream=[IO.File]::Open($walletMarker,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
try{$walletBytes=[Text.Encoding]::UTF8.GetBytes((@{at_utc=[DateTime]::UtcNow.ToString('o');source_sha256=$walletScope.source_sha256;native_prompt_requested=$false;maximum_queries=2;wallet_creation=$false}|ConvertTo-Json -Compress));$walletStream.Write($walletBytes,0,$walletBytes.Length);$walletStream.Flush($true)}finally{$walletStream.Dispose()}
[System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
@{installed_read_only_probe=$true;native_prompt_requested=$false;maximum_queries=2;wallet_creation=$false;security_bypassed=$false}|ConvertTo-Json -Compress
