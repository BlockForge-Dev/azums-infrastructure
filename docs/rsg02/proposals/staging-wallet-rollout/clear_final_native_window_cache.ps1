param([switch]$Execute)
$ErrorActionPreference='Stop'
$walletRoot=(Resolve-Path -LiteralPath 'C:/Users/hp/God').Path
$walletCandidate=Join-Path $walletRoot '.local/rsg02/20261121T222247Z-5e023960/native-stamp-completion-local'
$walletGate=Join-Path $walletCandidate 'validation-4e6e2eb2c1/complete.json'
$walletResult=Get-Content -LiteralPath $walletGate -Raw | ConvertFrom-Json
if($walletResult.status -ne 'PASS_LOCAL_NATIVE_DEVICE_WINDOW_CORE' -or @($walletResult.stages | Where-Object {$_.exit_code -ne 0 -or -not $_.source_unchanged}).Count){throw 'Completed successful source-bound native-window code gate required'}
$walletCutoff=(Get-Item -LiteralPath $walletGate).LastWriteTimeUtc
$walletStart=(Get-Item -LiteralPath (Join-Path $walletCandidate 'provider-check-e041b0f8eb/tests.log')).CreationTimeUtc
if(Get-Process -Name cargo,rustc,clippy-driver -ErrorAction SilentlyContinue){throw 'Active compiler: cache cleanup refused'}
$walletCache=(Resolve-Path -LiteralPath (Join-Path $walletRoot 'target/debug/incremental')).Path
if($walletCache -ne 'C:\Users\hp\God\target\debug\incremental'){throw 'Unexpected cache root'}
$walletEntries=@(Get-ChildItem -LiteralPath $walletCache -Directory | Where-Object {$_.Name -like 'azums_*' -and $_.LastWriteTimeUtc -ge $walletStart -and $_.LastWriteTimeUtc -le $walletCutoff} | Sort-Object LastWriteTimeUtc)
$walletPlan=@()
foreach($walletEntry in $walletEntries){
 $walletPath=(Resolve-Path -LiteralPath $walletEntry.FullName).Path
 if(-not $walletPath.StartsWith($walletCache+'\',[StringComparison]::OrdinalIgnoreCase) -or ($walletEntry.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Cache containment failed'}
 $walletChildren=@(Get-ChildItem -LiteralPath $walletPath -Recurse -Force)
 if($walletChildren | Where-Object {$_.Attributes -band [IO.FileAttributes]::ReparsePoint}){throw 'Linked cache refused'}
 $walletBytes=($walletChildren | Where-Object {-not $_.PSIsContainer} | Measure-Object -Property Length -Sum).Sum
 $walletPlan+=[pscustomobject]@{path=$walletPath;bytes=[long]$walletBytes}
}
if(-not $Execute){[ordered]@{mode='PLAN_OWN_COMPLETED_REBUILDABLE_INCREMENTAL_ONLY';entries=$walletPlan.Count;bytes=($walletPlan | Measure-Object bytes -Sum).Sum;free_bytes=([IO.DriveInfo]::new('C')).AvailableFreeSpace;source_or_evidence_deletion=$false}|ConvertTo-Json -Compress;exit 0}
$walletJournal=Join-Path $walletCandidate ('cache-maintenance-'+[Guid]::NewGuid().ToString('N')+'.jsonl')
$walletWriter=[IO.StreamWriter]::new([IO.File]::Open($walletJournal,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write))
try{
 $walletWriter.WriteLine((@{phase='plan';entries=$walletPlan;source_or_evidence_deletion=$false}|ConvertTo-Json -Depth 4 -Compress));$walletWriter.Flush()
 $walletRemoved=0;$walletReleased=[long]0
 foreach($walletEntry in $walletPlan){
  if(([IO.DriveInfo]::new('C')).AvailableFreeSpace -ge 12GB){break}
  if(Get-Process -Name cargo,rustc,clippy-driver -ErrorAction SilentlyContinue){throw 'Compiler started: stop cleanup'}
  $walletPath=(Resolve-Path -LiteralPath $walletEntry.path).Path
  if(-not $walletPath.StartsWith($walletCache+'\',[StringComparison]::OrdinalIgnoreCase) -or ((Get-Item -LiteralPath $walletPath).Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Final path containment failed'}
  Remove-Item -LiteralPath $walletPath -Recurse -Force
  $walletRemoved++;$walletReleased+=$walletEntry.bytes
  $walletWriter.WriteLine((@{phase='removed_rebuildable_cache';path=$walletPath;bytes=$walletEntry.bytes}|ConvertTo-Json -Compress));$walletWriter.Flush()
 }
 $walletDone=@{phase='completed';removed_entries=$walletRemoved;removed_bytes=$walletReleased;free_bytes=([IO.DriveInfo]::new('C')).AvailableFreeSpace;source_or_evidence_deletion=$false;provider_requests=0}
 $walletWriter.WriteLine(($walletDone|ConvertTo-Json -Compress));$walletWriter.Flush();$walletDone|ConvertTo-Json -Compress
}finally{$walletWriter.Dispose()}
