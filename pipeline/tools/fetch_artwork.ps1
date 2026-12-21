# Detached, resumable art acquisition. Safe to rerun after any interruption: finished files are skipped,
# 404s are remembered in artwork-unavailable.json, and 403/429/5xx stop the run (see the log) for review.
param([string]$Pack, [string]$Manifest, [string]$Art = "design/art", [string]$Report = "pipeline/out/artwork")
python -B -m pipeline.siero_pipeline.artwork --pack $Pack --art $Art --report $Report --acquire $Manifest --tolerate-missing *>> "$Report/acquire.log"
"exit $LASTEXITCODE $(Get-Date -Format s)" | Add-Content "$Report/acquire.log"
