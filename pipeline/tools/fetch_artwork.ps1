# Detached, resumable art acquisition. Safe to rerun after any interruption: finished files are skipped,
# 404s are remembered in artwork-unavailable.json, and 403/429/5xx stop the run (see the log) for review.
# Transient network timeouts are retried 60 s apart; the run gives up only after 8 attempts in a row that
# added no file and no 404 record. Policy failures are never retried.
param([string]$Pack, [string]$Manifest, [string]$Art = "design/art", [string]$Report = "pipeline/out/artwork")
function Get-Progress {
    $gone = "$Report/artwork-unavailable.json"
    "{0}:{1}" -f @(Get-ChildItem $Art -File).Count, $(if (Test-Path $gone) { (Get-Item $gone).Length } else { 0 })
}
$stalled = 0
while ($stalled -lt 8) {
    $before = Get-Progress
    $out = python -B -m pipeline.siero_pipeline.artwork --pack $Pack --art $Art --report $Report --acquire $Manifest --tolerate-missing 2>&1 | Out-String
    $code = $LASTEXITCODE
    $stalled = if ((Get-Progress) -eq $before) { $stalled + 1 } else { 0 }
    Add-Content "$Report/acquire.log" -Encoding utf8 ("{0} exit {1} stalled {2}`n{3}" -f (Get-Date -Format s), $code, $stalled, ($out.Substring([Math]::Max(0, $out.Length - 1500))))
    if ($code -eq 0 -or $out -notmatch "TimeoutError|timed out|URLError|ConnectionError|ConnectionResetError|ConnectionAbortedError|RemoteDisconnected") { break }
    Start-Sleep -Seconds 60
}
