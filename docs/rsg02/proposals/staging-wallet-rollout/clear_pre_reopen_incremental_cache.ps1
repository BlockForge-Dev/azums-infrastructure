param([switch]$Execute, [DateTime]$BeforeUtc = '2026-11-23T08:58:00Z')
$ErrorActionPreference = 'Stop'
$workspacePath = (Resolve-Path -LiteralPath 'C:\Users\hp\God').Path
$cachePath = (Resolve-Path -LiteralPath (Join-Path $workspacePath 'target\debug\incremental')).Path
if ($cachePath -ne 'C:\Users\hp\God\target\debug\incremental') { throw 'Unexpected compiler cache root' }
if (Get-Process -Name cargo,rustc -ErrorAction SilentlyContinue) { throw 'A Rust build is active' }
$cutoff = $BeforeUtc.ToUniversalTime()
if ($cutoff -gt [DateTime]::Parse('2026-11-23T08:58:00Z').ToUniversalTime()) { throw 'Only compiler caches from the completed local validation may be considered' }
$entries = @(Get-ChildItem -LiteralPath $cachePath -Directory | Where-Object { $_.Name -like 'azums_*' -and $_.LastWriteTimeUtc -lt $cutoff } | Sort-Object LastWriteTimeUtc)
$plan = @()
foreach ($entry in $entries) {
    $resolved = (Resolve-Path -LiteralPath $entry.FullName).Path
    if (-not $resolved.StartsWith($cachePath + '\', [StringComparison]::OrdinalIgnoreCase)) { throw 'Cache containment failed' }
    if ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Linked cache path refused' }
    $children = @(Get-ChildItem -LiteralPath $resolved -Recurse -Force)
    if ($children | Where-Object { $_.Attributes -band [IO.FileAttributes]::ReparsePoint }) { throw 'Linked cache contents refused' }
    $total = ($children | Where-Object { -not $_.PSIsContainer } | Measure-Object -Property Length -Sum).Sum
    $plan += [pscustomobject]@{path=$resolved; bytes=[long]$total; last_write_utc=$entry.LastWriteTimeUtc.ToString('o')}
}
if (-not $Execute) {
    [pscustomobject]@{mode='PLAN_OLD_REBUILDABLE_INCREMENTAL_ONLY';cache=$cachePath;cutoff_utc=$cutoff.ToString('o');entry_count=$plan.Count;sample=@($plan | Select-Object -First 4);total_bytes=($plan | Measure-Object bytes -Sum).Sum} | ConvertTo-Json -Depth 5
    exit 0
}
$journalRoot = Join-Path $workspacePath '.local\rsg02\20261121T222247Z-5e023960\registration-reopen-local'
$journalPath = Join-Path $journalRoot ('cache-maintenance-' + [Guid]::NewGuid().ToString('N') + '.jsonl')
$writer = [IO.StreamWriter]::new([IO.File]::Open($journalPath, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write))
try {
    $writer.WriteLine((@{phase='planned';cache=$cachePath;entries=$plan;source_or_evidence_deletion=$false} | ConvertTo-Json -Depth 5 -Compress)); $writer.Flush()
    $removed=0; $released=[long]0
    foreach ($entry in $plan) {
        $available = ([IO.DriveInfo]::new('C')).AvailableFreeSpace
        if ($available -ge 12GB) { break }
        $resolved = (Resolve-Path -LiteralPath $entry.path).Path
        if (-not $resolved.StartsWith($cachePath + '\', [StringComparison]::OrdinalIgnoreCase)) { throw 'Final delete containment failed' }
        if ((Get-Item -LiteralPath $resolved).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Final linked path refused' }
        Remove-Item -LiteralPath $resolved -Recurse -Force
        $removed++; $released += $entry.bytes
        $writer.WriteLine((@{phase='removed_rebuildable_cache';path=$resolved;bytes=$entry.bytes} | ConvertTo-Json -Compress)); $writer.Flush()
    }
    $result = @{phase='completed';removed_entries=$removed;removed_bytes=$released;free_bytes=([IO.DriveInfo]::new('C')).AvailableFreeSpace;provider_calls=0;source_or_evidence_deletion=$false}
    $writer.WriteLine(($result | ConvertTo-Json -Compress)); $writer.Flush()
    $result | ConvertTo-Json -Compress
} finally { $writer.Dispose() }
