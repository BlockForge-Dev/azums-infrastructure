$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
$walletBase='C:/Users/hp/God/.local/rsg02/20261121T222247Z-5e023960/accepted-passkey-finalization-local'
$walletPointer=Get-Content (Join-Path $walletBase 'current-detached-readproof.json') -Raw|ConvertFrom-Json
$walletFolder=(Resolve-Path (Join-Path 'C:/Users/hp/God' $walletPointer.folder)).Path
if(-not $walletFolder.StartsWith((Resolve-Path $walletBase).Path+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Wrong private case folder'}
$walletReview=Get-Content (Join-Path $walletFolder 'active-review.private.json') -Raw|ConvertFrom-Json
if(Test-Path (Join-Path $walletFolder 'dispatch-once.json')){throw 'Original query already consumed; no retry'}
$walletStop=[DateTimeOffset]::FromUnixTimeSeconds($walletReview.expires_epoch).UtcDateTime
$walletCapsule=$null
while(-not $walletCapsule -and [DateTime]::UtcNow -lt $walletStop){
 $walletRoot=[System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]57412282)
 if($walletRoot.Current.ProcessId -ne 12132){throw 'Reviewed browser unavailable; no capture'}
 $walletCapsule=$walletRoot.FindFirst([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,'Encrypted read-only approval capsule')))
 if(-not $walletCapsule){Start-Sleep -Milliseconds 250}
}
if(-not $walletCapsule){throw 'Original read-only window ended without a capsule; no request sent'}
$walletCipher=$walletCapsule.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value
if($walletCipher.Length -gt 16384){throw 'Ciphertext bound exceeded'}
$walletData=$walletCipher|ConvertFrom-Json
if($walletData.version -ne 1 -or $walletData.nonce -ne $walletReview.nonce){throw 'Encrypted capsule does not match original scope'}
$walletStream=[IO.File]::Open((Join-Path $walletFolder 'capsule.json'),[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
try{$walletBytes=[Text.Encoding]::UTF8.GetBytes($walletCipher);$walletStream.Write($walletBytes,0,$walletBytes.Length);$walletStream.Flush($true)}finally{$walletStream.Dispose()}
python C:/Users/hp/God/docs/rsg02/proposals/staging-wallet-rollout/detached_transport.py consume $walletFolder
exit $LASTEXITCODE
