param([Parameter(Mandatory=$true)][string]$CaseFolder,[long]$ReviewedWindowHandle=57412282)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;using System.Runtime.InteropServices;
public class AzumsFinalDevice {
 [DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int n);
 [DllImport("user32.dll")]public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")]public static extern void mouse_event(uint flags,uint dx,uint dy,uint data,UIntPtr extra);
}
'@
$walletBase=(Resolve-Path -LiteralPath 'C:/Users/hp/God/.local/rsg02/20261121T222247Z-5e023960/accepted-passkey-finalization-local').Path
$walletFolder=(Resolve-Path -LiteralPath $CaseFolder).Path
if(-not $walletFolder.StartsWith($walletBase+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Private case folder outside exact wallet workspace'}
$walletAttempt='314db30e-3943-47f9-9409-8db7f479451b'
$walletIntent='98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d'
$walletReady=Get-Content -LiteralPath (Join-Path $walletFolder 'device-ready.json') -Raw | ConvertFrom-Json
$walletReserved=Get-Content -LiteralPath (Join-Path $walletFolder 'reserved-status.json') -Raw | ConvertFrom-Json
if($walletReady.status -ne 'READY_FOR_ONE_UNFUNDED_NATIVE_CREATE' -or $walletReady.candidate_id -ne $walletAttempt -or $walletReady.intent_sha256 -ne $walletIntent -or $walletReady.native_device_approval_required -ne $true -or $walletReady.funding_authorized -ne $false -or -not $walletReady.user_ready_reference){throw 'Exact fresh founder device readiness required'}
if($walletReserved.id -ne $walletAttempt -or $walletReserved.intent_sha256 -ne $walletIntent -or $walletReserved.state -ne 'reserved' -or $walletReserved.dispatch_attempts -ne 1 -or $null -ne $walletReserved.closed_at -or $walletReserved.continuation.accepted_registration_finalization -ne $true){throw 'Original consumed reservation required'}
$walletExpiry=[DateTime]::Parse($walletReserved.expires_at_utc+'Z').ToUniversalTime()
$walletArmed=[DateTime]::Parse($walletReserved.armed_at_utc+'Z').ToUniversalTime()
if([DateTime]::UtcNow -lt $walletArmed -or [DateTime]::UtcNow -ge $walletExpiry -or ($walletExpiry-$walletArmed).TotalSeconds -gt 900){throw 'Outside original bounded creation window'}
$walletSourcePath=Join-Path $walletFolder 'device-source.js'
$walletSource=[IO.File]::ReadAllText($walletSourcePath,[Text.Encoding]::UTF8)
$walletSourceSha=(Get-FileHash -LiteralPath $walletSourcePath -Algorithm SHA256).Hash.ToLower()
if($walletSource.Length -gt 32768 -or $walletSourceSha -ne $walletReady.device_source_sha256 -or -not $walletSource.Contains($walletAttempt)){throw 'Exact frozen device helper required'}
$walletHandle=[IntPtr]$ReviewedWindowHandle
$walletRoot=[System.Windows.Automation.AutomationElement]::FromHandle($walletHandle)
if($ReviewedWindowHandle -ne 57412282 -or $walletRoot.Current.ProcessId -ne 12132){throw 'Exact reviewed normal Turnkey window required'}
$walletBar=$walletRoot.FindFirst([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,'Address and search bar')))
if($walletBar.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value -notin @('https://app.turnkey.com/users','app.turnkey.com/users')){throw 'Exact Turnkey origin/path required'}
[void][AzumsFinalDevice]::ShowWindow($walletHandle,9)
[void][AzumsFinalDevice]::SetForegroundWindow($walletHandle)
if([AzumsFinalDevice]::GetForegroundWindow() -ne $walletHandle){throw 'Provider not foreground; no input'}
$walletElements=$walletRoot.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
foreach($walletElement in $walletElements){if($walletElement.Current.Name -match 'allow pasting|Don.t paste code|scammed|self.XSS'){throw 'Chrome protection active; no bypass'}}
$walletEditors=@($walletElements | Where-Object {$_.Current.Name -eq 'Console prompt' -and $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Edit})
if($walletEditors.Count -ne 1){throw 'Unique normal console editor required'}
$walletValue=$walletEditors[0].GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
if($walletValue.Current.IsReadOnly){throw 'Normal writable console required'}
$walletExpected=$walletSource.Replace("`r`n","`n").Trim()
$walletExisting=$walletValue.Current.Value.Replace("`r`n","`n").Trim()
$walletEntered=$walletExisting -ceq $walletExpected
if($walletExisting -and -not $walletEntered){throw 'Unrecognized console draft retained; no overwrite or execution'}
$walletPoint=$walletEditors[0].GetClickablePoint()
if(-not $walletEditors[0].Current.BoundingRectangle.Contains($walletPoint)){throw 'Exact console click unavailable'}
[void][AzumsFinalDevice]::SetCursorPos([int]$walletPoint.X,[int]$walletPoint.Y)
[AzumsFinalDevice]::mouse_event(2,0,0,0,[UIntPtr]::Zero)
[AzumsFinalDevice]::mouse_event(4,0,0,0,[UIntPtr]::Zero)
Start-Sleep -Milliseconds 100
if([AzumsFinalDevice]::GetForegroundWindow() -ne $walletHandle -or [System.Windows.Automation.AutomationElement]::FocusedElement.Current.Name -ne 'Console prompt'){throw 'Exact foreground console focus required'}
if(-not $walletEntered){
 [System.Windows.Forms.Clipboard]::SetText($walletSource)
 [System.Windows.Forms.SendKeys]::SendWait('^v')
 Start-Sleep -Milliseconds 300
}
$walletElements=$walletRoot.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
foreach($walletElement in $walletElements){if($walletElement.Current.Name -match 'allow pasting|Don.t paste code|scammed|self.XSS'){throw 'Chrome protection active; no bypass'}}
if($walletValue.Current.Value.Replace("`r`n","`n").Trim() -cne $walletExpected){throw 'Exact device source readback failed; no execution'}
if(-not $walletEntered){[System.Windows.Forms.Clipboard]::Clear()}
if([AzumsFinalDevice]::GetForegroundWindow() -ne $walletHandle -or [DateTime]::UtcNow -ge $walletExpiry){throw 'Foreground or creation window changed; no execution'}
$walletMarker=Join-Path $walletFolder 'device-execution-requested.json'
$walletStream=[IO.File]::Open($walletMarker,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
try{
 $walletRecord=@{candidate_id=$walletAttempt;intent_sha256=$walletIntent;device_source_sha256=$walletSourceSha;at_utc=[DateTime]::UtcNow.ToString('o');native_approval_still_required=$true;no_automatic_retry=$true}
 $walletBytes=[Text.Encoding]::UTF8.GetBytes(($walletRecord|ConvertTo-Json -Compress))
 $walletStream.Write($walletBytes,0,$walletBytes.Length);$walletStream.Flush($true)
}finally{$walletStream.Dispose()}
[System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
[ordered]@{device_review_open_requested=$true;candidate_id=$walletAttempt;native_customer_device_required=$true;credentials_read=$false;security_bypassed=$false;funds_authorized=$false}|ConvertTo-Json -Compress
