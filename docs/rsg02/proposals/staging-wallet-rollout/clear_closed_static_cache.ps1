param([switch]$Execute)
$ErrorActionPreference='Stop'
$walletRoot=(Resolve-Path -LiteralPath 'C:/Users/hp/God').Path
$walletBase=Join-Path $walletRoot '.local/rsg02/20261121T222247Z-5e023960/native-stamp-completion-local'
$walletGate=Get-Content -LiteralPath (Join-Path $walletBase 'validation-4e6e2eb2c1/complete.json') -Raw | ConvertFrom-Json
$walletPacket=Get-Content -LiteralPath (Join-Path $walletRoot 'docs/rsg02/native-window-local-result.json') -Raw | ConvertFrom-Json
if($walletGate.status -ne 'PASS_LOCAL_NATIVE_DEVICE_WINDOW_CORE' -or $walletPacket.status -ne 'PASS_LOCAL_NATIVE_WINDOW_COMPONENT_GATES' -or $walletPacket.source_sha256 -ne $walletGate.source_sha256){throw 'Matching sealed source/code evidence required'}
if(Get-Process -Name cargo,rustc,clippy-driver -ErrorAction SilentlyContinue){throw 'Active compiler: no cache deletion'}
if(Get-Process | Where-Object {$_.ProcessName -like 'azums*'}){throw 'Active Azums process: preserve outputs'}
$walletCache=(Resolve-Path -LiteralPath (Join-Path $walletRoot 'target/debug/deps')).Path
if($walletCache -ne 'C:\Users\hp\God\target\debug\deps' -or ((Get-Item -LiteralPath $walletCache).Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Unexpected or linked cache root'}
$walletFiles=@(Get-ChildItem -LiteralPath $walletCache -File | Where-Object {$_.Extension -in @('.rlib','.rmeta') -and -not ($_.Attributes -band [IO.FileAttributes]::ReparsePoint)} | Sort-Object LastWriteTimeUtc)
foreach($walletFile in $walletFiles){
 $walletPath=(Resolve-Path -LiteralPath $walletFile.FullName).Path
 if(-not $walletPath.StartsWith($walletCache+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Static cache containment failed'}
}
if(-not $Execute){[ordered]@{mode='PLAN_REBUILDABLE_STATIC_AND_TYPE_METADATA_ONLY';files=$walletFiles.Count;logical_bytes=($walletFiles|Measure-Object Length -Sum).Sum;free_bytes=([IO.DriveInfo]::new('C')).AvailableFreeSpace;executables_or_dlls_or_pdbs=0;source_or_evidence_deletion=$false}|ConvertTo-Json -Compress;exit 0}
$walletJournal=Join-Path $walletBase ('static-cache-maintenance-'+[Guid]::NewGuid().ToString('N')+'.jsonl')
$walletWriter=[IO.StreamWriter]::new([IO.File]::Open($walletJournal,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write))
try{
 $walletRemoved=0;$walletBytes=[long]0;$walletBefore=([IO.DriveInfo]::new('C')).AvailableFreeSpace
 $walletWriter.WriteLine((@{phase='plan';root=$walletCache;extensions=@('.rlib','.rmeta');files=$walletFiles.Count;source_or_evidence_deletion=$false}|ConvertTo-Json -Compress));$walletWriter.Flush()
 foreach($walletFile in $walletFiles){
  if(([IO.DriveInfo]::new('C')).AvailableFreeSpace -ge 10GB){break}
  if(Get-Process -Name cargo,rustc,clippy-driver -ErrorAction SilentlyContinue){throw 'Compiler started: stop cache deletion'}
  if(Get-Process | Where-Object {$_.ProcessName -like 'azums*'}){throw 'Azums process started: stop cache deletion'}
  $walletPath=(Resolve-Path -LiteralPath $walletFile.FullName).Path
  $walletCurrent=Get-Item -LiteralPath $walletPath
  if(-not $walletPath.StartsWith($walletCache+'\',[StringComparison]::OrdinalIgnoreCase) -or $walletCurrent.Extension -notin @('.rlib','.rmeta') -or ($walletCurrent.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Final static cache containment failed'}
  Remove-Item -LiteralPath $walletPath -Force
  $walletRemoved++;$walletBytes+=$walletFile.Length
  $walletWriter.WriteLine((@{phase='removed_rebuildable_static_cache';path=$walletPath;bytes=$walletFile.Length}|ConvertTo-Json -Compress));$walletWriter.Flush()
 }
 $walletDone=@{phase='completed';removed_files=$walletRemoved;removed_logical_bytes=$walletBytes;free_bytes=([IO.DriveInfo]::new('C')).AvailableFreeSpace;released_bytes=([IO.DriveInfo]::new('C')).AvailableFreeSpace-$walletBefore;executables_or_dlls_or_pdbs=0;source_or_evidence_deletion=$false;provider_requests=0}
 $walletWriter.WriteLine(($walletDone|ConvertTo-Json -Compress));$walletWriter.Flush();$walletDone|ConvertTo-Json -Compress
}finally{$walletWriter.Dispose()}
