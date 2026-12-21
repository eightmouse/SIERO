# Detached, resumable art acquisition. Safe to rerun after any interruption: finished files are skipped,
# 404s are remembered in artwork-unavailable.json, and 403/429/5xx stop the run (see the log) for review.
# Transient network timeouts are retried (up to 8 reruns, 60 s apart); policy failures are never retried.
param([string]$Pack, [string]$Manifest, [string]$Art = "design/art", [string]$Report = "pipeline/out/artwork")
for ($attempt = 1; $attempt -le 8; $attempt++) {
    $out = python -B -m pipeline.siero_pipeline.artwork --pack $Pack --art $Art --report $Report --acquire $Manifest --tolerate-missing 2>&1 | Out-String
    $code = $LASTEXITCODE
    Add-Content "$Report/acquire.log" -Encoding utf8 ("{0} exit {1} attempt {2}`n{3}" -f (Get-Date -Format s), $code, $attempt, ($out.Substring([Math]::Max(0, $out.Length - 1500))))
    if ($code -eq 0 -or $out -notmatch "TimeoutError|timed out|URLError|ConnectionError|RemoteDisconnected") { break }
    Start-Sleep -Seconds 60
}
