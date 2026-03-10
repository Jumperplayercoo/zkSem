param(
    [string]$Manifest = "benchmarks/scalability/manifest.csv",
    [string]$ExpectedDir = "benchmarks/scalability/expected",
    [string]$Seeds = "1,2,3,4,5,6,7,8,9,10",
    [int]$BudgetSec = 2,
    [int]$MaxTests = 64,
    [int]$TimeoutMs = 30000,
    [switch]$NoPlots
)

$ErrorActionPreference = "Stop"

$repo = Split-Path -Parent $PSScriptRoot
Set-Location $repo

if (-not (Test-Path $Manifest)) {
    throw "Missing manifest at $Manifest"
}
if (-not (Test-Path $ExpectedDir)) {
    throw "Missing expected dir at $ExpectedDir"
}

$suite = Split-Path -Leaf (Split-Path -Parent $Manifest)
Write-Host "Running multi-seed sweep for suite: $suite"

$seedList = $Seeds.Split(",") | ForEach-Object { $_.Trim() } | Where-Object { $_ -ne "" } | ForEach-Object { [int]$_ }
if ($seedList.Count -eq 0) {
    throw "No seeds supplied."
}

foreach ($seed in $seedList) {
    Write-Host "=== Seed $seed ==="
    cargo run -q -p zksem -- validate `
        --manifest $Manifest `
        --expected_dir $ExpectedDir `
        --budget_sec $BudgetSec `
        --max_tests $MaxTests `
        --seed $seed `
        --timeout_ms $TimeoutMs

    $validate = Get-ChildItem out/validate/validate_*.json `
        | Sort-Object LastWriteTime -Descending `
        | Select-Object -First 1
    if (-not $validate) {
        throw "No validate report produced for seed $seed"
    }

    $outDir = "out/analysis/$($suite)_seed$seed"
    $args = @(
        "scripts/analyze_scalability.py",
        "--manifest", $Manifest,
        "--validate-report", $validate.FullName,
        "--out-dir", $outDir
    )
    if ($NoPlots.IsPresent) {
        $args += "--no-plots"
    }
    python @args
}

$aggOut = "out/analysis/$($suite)_aggregate_$([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())"
$aggArgs = @(
    "scripts/aggregate_scalability_runs.py",
    "--input-glob", "out/analysis/$($suite)_seed*/per_case_metrics.csv",
    "--out-dir", $aggOut
)
if ($NoPlots.IsPresent) {
    $aggArgs += "--no-plots"
}
python @aggArgs

Write-Host "Multi-seed sweep complete: $aggOut"
