param([long]$ReviewedWindowHandle=57412282)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName System.Windows.Forms
Add-Type 'using System;using System.Runtime.InteropServices;public class AzumsArmReadProof{[DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();[DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);}'
$walletBase='C:/Users/hp/God/.local/rsg02/20261121T222247Z-5e023960/accepted-passkey-finalization-local'
$walletPointer=Get-Content (Join-Path $walletBase 'current-detached-readproof.json') -Raw|ConvertFrom-Json
$walletFolder=(Resolve-Path (Join-Path 'C:/Users/hp/God' $walletPointer.folder)).Path
if(-not $walletFolder.StartsWith((Resolve-Path $walletBase).Path+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Wrong private proof folder'}
$walletActive=Get-Content (Join-Path $walletFolder 'active-scope.json') -Raw|ConvertFrom-Json
$walletReview=Get-Content (Join-Path $walletFolder 'active-review.private.json') -Raw|ConvertFrom-Json
$walletEpoch=[DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
if($walletActive.status -ne 'ACTIVE_EXACT_READ_ONLY_ENCRYPTED_PROOF' -or $walletActive.scope_sha256 -ne $walletPointer.scope_sha256 -or $walletActive.maximum_queries -ne 1 -or $walletActive.wallet_creation -ne $false -or $walletEpoch -lt $walletActive.issued_epoch -or $walletEpoch -ge $walletActive.expires_epoch -or $walletActive.expires_epoch-$walletActive.issued_epoch -gt 300){throw 'Exact unexpired read-only scope required'}
if(Test-Path (Join-Path $walletFolder 'armed-once.json')){throw 'Already armed; inspect without renewing or replaying'}
$walletSourcePath=Join-Path $walletFolder 'active-source.js'
if((Get-FileHash $walletSourcePath -Algorithm SHA256).Hash.ToLower() -ne $walletActive.source_sha256){throw 'Frozen arm source changed'}
$walletSource=[IO.File]::ReadAllText($walletSourcePath).Trim()
if($walletSource.Length -gt 1024 -or $walletSource -notmatch '^document\.getElementById\('){throw 'Exact short arming expression only'}
$walletHandle=[IntPtr]$ReviewedWindowHandle
$walletRoot=[System.Windows.Automation.AutomationElement]::FromHandle($walletHandle)
if($ReviewedWindowHandle -ne 57412282 -or $walletRoot.Current.ProcessId -ne 12132){throw 'Exact reviewed browser required'}
$walletBar=$walletRoot.FindFirst([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,'Address and search bar')))
if($walletBar.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value -notin @('app.turnkey.com/users','https://app.turnkey.com/users')){throw 'Exact allowed native origin required'}
[void][AzumsArmReadProof]::SetForegroundWindow($walletHandle)
if([AzumsArmReadProof]::GetForegroundWindow() -ne $walletHandle){throw 'Chrome not foreground; no input'}
$walletPrompt=$walletRoot.FindFirst([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,'Console prompt')))
if(-not $walletPrompt){
 [System.Windows.Forms.SendKeys]::SendWait('^+j')
 $walletEditorStop=[DateTime]::UtcNow.AddSeconds(15)
 do{$walletPrompt=$walletRoot.FindFirst([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,'Console prompt')));if(-not $walletPrompt){Start-Sleep -Milliseconds 100}}while(-not $walletPrompt -and [DateTime]::UtcNow -lt $walletEditorStop)
}
if(-not $walletPrompt){throw 'Prepared normal console unavailable'}
$walletValue=$walletPrompt.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
$walletExisting=$walletValue.Current.Value.Trim()
if($walletExisting -and $walletExisting -cne $walletSource){throw 'Unknown draft retained; no overwrite'}
$walletPrompt.SetFocus()
if([System.Windows.Automation.AutomationElement]::FocusedElement.Current.Name -ne 'Console prompt'){throw 'Console focus required'}
if(-not $walletExisting){$walletValue.SetValue($walletSource);$walletStop=[DateTime]::UtcNow.AddSeconds(3);do{Start-Sleep -Milliseconds 100}while($walletValue.Current.Value.Trim() -cne $walletSource -and [DateTime]::UtcNow -lt $walletStop)}
if($walletValue.Current.Value.Trim() -cne $walletSource){throw 'Complete arming expression mismatch; no execution'}
$walletStream=[IO.File]::Open((Join-Path $walletFolder 'armed-once.json'),[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
try{$walletBytes=[Text.Encoding]::UTF8.GetBytes((@{source_sha256=$walletActive.source_sha256;nonce=$walletReview.nonce;at_utc=[DateTime]::UtcNow.ToString('o');maximum_queries=1;wallet_creation=$false}|ConvertTo-Json -Compress));$walletStream.Write($walletBytes,0,$walletBytes.Length);$walletStream.Flush($true)}finally{$walletStream.Dispose()}
[System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
Start-Sleep -Milliseconds 300
$walletNodes=$walletRoot.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
$walletExpected='AWAITING_NATIVE_READ_ONLY_APPROVAL'+"`nProof: "+$walletReview.nonce
$walletStatus=@($walletNodes|Where-Object {$_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Text -and $_.Current.Name.Replace("`r`n","`n").Trim() -ceq $walletExpected})
if($walletStatus.Count -ne 1){throw 'Armed card not confirmed; do not request device or retry arm'}
$walletButton=$walletRoot.FindFirst([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,'Approve encrypted read-only connection check')))
if(-not $walletButton -or -not $walletButton.Current.IsEnabled){throw 'Exact enabled read-only button required'}
$walletButton.SetFocus()
if([System.Windows.Automation.AutomationElement]::FocusedElement.Current.Name -ne 'Approve encrypted read-only connection check'){throw 'Visible page button focus required before native prompt'}
$walletButton.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
@{native_read_only_prompt_requested=$true;maximum_queries=1;browser_network_requests=0;wallet_creation=$false;expires_epoch=$walletActive.expires_epoch}|ConvertTo-Json -Compress
