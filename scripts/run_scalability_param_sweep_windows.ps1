param(
    [string]$Manifest = "benchmarks/scalability/manifest.csv",
    [string]$ExpectedDir = "benchmarks/scalability/expected",
    [ValidateSet("budget_sec", "max_tests")]
    [string]$SweepParam = "budget_sec",
    [string]$Values = "1,2,4,8",
    [int]$Seed = 7,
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
$parsed = $Values.Split(",") | ForEach-Object { $_.Trim() } | Where-Object { $_ -ne "" } | ForEach-Object { [int]$_ }
if ($parsed.Count -eq 0) {
    throw "No sweep values supplied."
}

Write-Host "Running $SweepParam sweep for suite: $suite"

foreach ($v in $parsed) {
    $runBudget = $BudgetSec
    $runMaxTests = $MaxTests
    if ($SweepParam -eq "budget_sec") { $runBudget = $v }
    if ($SweepParam -eq "max_tests") { $runMaxTests = $v }

    Write-Host "=== $SweepParam = $v ==="
    cargo run -q -p zksem -- validate `
        --manifest $Manifest `
        --expected_dir $ExpectedDir `
        --budget_sec $runBudget `
        --max_tests $runMaxTests `
        --seed $Seed `
        --timeout_ms $TimeoutMs

    $validate = Get-ChildItem out/validate/validate_*.json `
        | Sort-Object LastWriteTime -Descending `
        | Select-Object -First 1
    if (-not $validate) {
        throw "No validate report produced for value $v"
    }

    $outDir = "out/analysis/$($suite)_$($SweepParam)_$v"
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

$aggOut = "out/analysis/$($suite)_$($SweepParam)_aggregate_$([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())"
$aggArgs = @(
    "scripts/aggregate_scalability_runs.py",
    "--input-glob", "out/analysis/$($suite)_$($SweepParam)_*/per_case_metrics.csv",
    "--out-dir", $aggOut
)
if ($NoPlots.IsPresent) {
    $aggArgs += "--no-plots"
}
python @aggArgs

Write-Host "$SweepParam sweep complete: $aggOut"
