param([switch]$Execute)
$ErrorActionPreference='Stop'
$walletRoot=(Resolve-Path -LiteralPath 'C:/Users/hp/God').Path
$walletBase=Join-Path $walletRoot '.local/rsg02/20261121T222247Z-5e023960/native-stamp-completion-local'
if(Get-Process -Name cargo,rustc,clippy-driver -ErrorAction SilentlyContinue){throw 'Active compiler; no output compression'}
if(Get-Process | Where-Object {$_.ProcessName -like 'azums*'}){throw 'A local Azums program is active; preserve its outputs'}
$walletCache=(Resolve-Path -LiteralPath (Join-Path $walletRoot 'target/debug/deps')).Path
if($walletCache -ne 'C:\Users\hp\God\target\debug\deps'){throw 'Unexpected output directory'}
$walletCutoff=(Get-Item -LiteralPath (Join-Path $walletBase 'provider-check-e041b0f8eb/tests.log')).CreationTimeUtc
$walletFiles=@(Get-ChildItem -LiteralPath $walletCache -File | Where-Object {
 $_.Name -match '^(lib)?azums_' -and $_.Extension -in @('.pdb','.rlib') -and $_.Length -gt 32MB -and $_.LastWriteTimeUtc -lt $walletCutoff -and
 -not ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -and -not ($_.Attributes -band [IO.FileAttributes]::Compressed)
} | Sort-Object Length -Descending)
foreach($walletFile in $walletFiles){
 $walletPath=(Resolve-Path -LiteralPath $walletFile.FullName).Path
 if(-not $walletPath.StartsWith($walletCache+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Output containment failed'}
}
if(-not $Execute){[ordered]@{mode='PLAN_REVERSIBLE_COMPRESSION_ONLY';files=$walletFiles.Count;logical_bytes=($walletFiles|Measure-Object Length -Sum).Sum;free_bytes=([IO.DriveInfo]::new('C')).AvailableFreeSpace;deletions=0;source_changes=0}|ConvertTo-Json -Compress;exit 0}
$walletJournal=Join-Path $walletBase ('output-compression-'+[Guid]::NewGuid().ToString('N')+'.jsonl')
$walletWriter=[IO.StreamWriter]::new([IO.File]::Open($walletJournal,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write))
try{
 $walletBefore=([IO.DriveInfo]::new('C')).AvailableFreeSpace;$walletCount=0
 foreach($walletFile in $walletFiles){
  if(([IO.DriveInfo]::new('C')).AvailableFreeSpace -ge 10GB){break}
  if(Get-Process -Name cargo,rustc,clippy-driver -ErrorAction SilentlyContinue){throw 'Compiler started; stop compression'}
  if(Get-Process | Where-Object {$_.ProcessName -like 'azums*'}){throw 'Azums process started; stop compression'}
  $walletPath=(Resolve-Path -LiteralPath $walletFile.FullName).Path
  if(-not $walletPath.StartsWith($walletCache+'\',[StringComparison]::OrdinalIgnoreCase) -or ((Get-Item -LiteralPath $walletPath).Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Final output containment failed'}
  $walletHash=(Get-FileHash -LiteralPath $walletPath -Algorithm SHA256).Hash
  $walletWriter.WriteLine((@{phase='before';path=$walletPath;sha256=$walletHash;bytes=$walletFile.Length}|ConvertTo-Json -Compress));$walletWriter.Flush()
  & compact.exe /C /I /Q $walletPath | Out-Null
  if($LASTEXITCODE -ne 0){throw 'Compression failed; output retained'}
  if((Get-FileHash -LiteralPath $walletPath -Algorithm SHA256).Hash -ne $walletHash){throw 'Output byte identity verification failed'}
  $walletCount++
  $walletWriter.WriteLine((@{phase='verified';path=$walletPath;sha256=$walletHash;content_unchanged=$true}|ConvertTo-Json -Compress));$walletWriter.Flush()
 }
 $walletDone=@{phase='completed';compressed_files=$walletCount;free_bytes=([IO.DriveInfo]::new('C')).AvailableFreeSpace;released_bytes=([IO.DriveInfo]::new('C')).AvailableFreeSpace-$walletBefore;deletions=0;source_changes=0;provider_requests=0}
 $walletWriter.WriteLine(($walletDone|ConvertTo-Json -Compress));$walletWriter.Flush();$walletDone|ConvertTo-Json -Compress
}finally{$walletWriter.Dispose()}
