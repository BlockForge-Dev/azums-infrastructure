param([switch]$Execute)
$ErrorActionPreference='Stop'
$walletWorkspace=(Resolve-Path -LiteralPath 'C:/Users/hp/God').Path
$walletBase=Join-Path $walletWorkspace '.local/rsg02/20261121T222247Z-5e023960/accepted-passkey-finalization-local'
$walletCore=Get-ChildItem -LiteralPath $walletBase -Directory -Filter 'validation-*' | ForEach-Object {Get-Item -LiteralPath (Join-Path $_.FullName 'complete.json') -ErrorAction SilentlyContinue} | Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1
$walletFinancial=Get-ChildItem -LiteralPath $walletBase -Directory -Filter 'financial-*' | ForEach-Object {Get-Item -LiteralPath (Join-Path $_.FullName 'result.json') -ErrorAction SilentlyContinue} | Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1
if(-not $walletCore -or -not $walletFinancial){throw 'Completed wallet core and financial gates required before cache cleanup'}
$walletCoreResult=Get-Content -LiteralPath $walletCore.FullName -Raw | ConvertFrom-Json
$walletFinancialResult=Get-Content -LiteralPath $walletFinancial.FullName -Raw | ConvertFrom-Json
if($walletCoreResult.status -ne 'PASS_LOCAL_ACCEPTED_PASSKEY_FINALIZATION_CORE' -or $walletFinancialResult.status -ne 'PASS_LOCAL_RESTRICTED_FINANCIAL_REGRESSION' -or $walletFinancialResult.source_sha256 -ne $walletCoreResult.source_sha256){throw 'Exact passing source-bound gates required'}
if(Get-Process -Name cargo,rustc -ErrorAction SilentlyContinue){throw 'Rust compilation is active; no cache deletion'}
$walletCutoff=$walletFinancial.LastWriteTimeUtc
$walletCache=(Resolve-Path -LiteralPath (Join-Path $walletWorkspace 'target/debug/incremental')).Path
if($walletCache -ne 'C:\Users\hp\God\target\debug\incremental'){throw 'Unexpected compiler cache root'}
$walletEntries=@(Get-ChildItem -LiteralPath $walletCache -Directory | Where-Object {$_.Name -like 'azums_*' -and $_.LastWriteTimeUtc -lt $walletCutoff} | Sort-Object LastWriteTimeUtc)
$walletPlan=@()
foreach($walletEntry in $walletEntries){
 $walletResolved=(Resolve-Path -LiteralPath $walletEntry.FullName).Path
 if(-not $walletResolved.StartsWith($walletCache+'\',[StringComparison]::OrdinalIgnoreCase) -or ($walletEntry.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Cache path containment failed'}
 $walletChildren=@(Get-ChildItem -LiteralPath $walletResolved -Recurse -Force)
 if($walletChildren | Where-Object {$_.Attributes -band [IO.FileAttributes]::ReparsePoint}){throw 'Linked cache contents refused'}
 $walletBytes=($walletChildren | Where-Object {-not $_.PSIsContainer} | Measure-Object -Property Length -Sum).Sum
 $walletPlan+=[pscustomobject]@{path=$walletResolved;bytes=[long]$walletBytes}
}
if(-not $Execute){[ordered]@{mode='PLAN_COMPLETED_REBUILDABLE_INCREMENTAL_ONLY';entries=$walletPlan.Count;bytes=($walletPlan | Measure-Object bytes -Sum).Sum;cutoff_utc=$walletCutoff.ToString('o');free_bytes=([IO.DriveInfo]::new('C')).AvailableFreeSpace}|ConvertTo-Json -Compress;exit 0}
$walletJournal=Join-Path $walletBase ('cache-maintenance-'+[Guid]::NewGuid().ToString('N')+'.jsonl')
$walletWriter=[IO.StreamWriter]::new([IO.File]::Open($walletJournal,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write))
try{
 $walletWriter.WriteLine((@{phase='planned';entries=$walletPlan;source_or_evidence_deletion=$false}|ConvertTo-Json -Depth 4 -Compress));$walletWriter.Flush()
 $walletRemoved=0;$walletReleased=[long]0
 foreach($walletEntry in $walletPlan){
  if(([IO.DriveInfo]::new('C')).AvailableFreeSpace -ge 12GB){break}
  if(Get-Process -Name cargo,rustc -ErrorAction SilentlyContinue){throw 'Rust build started; stop cache maintenance'}
  $walletResolved=(Resolve-Path -LiteralPath $walletEntry.path).Path
  if(-not $walletResolved.StartsWith($walletCache+'\',[StringComparison]::OrdinalIgnoreCase) -or ((Get-Item -LiteralPath $walletResolved).Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Final cache containment failed'}
  Remove-Item -LiteralPath $walletResolved -Recurse -Force
  $walletRemoved++;$walletReleased+=$walletEntry.bytes
  $walletWriter.WriteLine((@{phase='removed_rebuildable_cache';path=$walletResolved;bytes=$walletEntry.bytes}|ConvertTo-Json -Compress));$walletWriter.Flush()
 }
 $walletResult=@{phase='completed';removed_entries=$walletRemoved;removed_bytes=$walletReleased;free_bytes=([IO.DriveInfo]::new('C')).AvailableFreeSpace;source_or_evidence_deletion=$false;provider_requests=0}
 $walletWriter.WriteLine(($walletResult|ConvertTo-Json -Compress));$walletWriter.Flush();$walletResult|ConvertTo-Json -Compress
}finally{$walletWriter.Dispose()}
