param(
    [string]$Manifest = "benchmarks/scalability/manifest.csv",
    [string]$ExpectedDir = "benchmarks/scalability/expected",
    [int]$RepeatCount = 3,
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
if ($RepeatCount -lt 1) {
    throw "RepeatCount must be >= 1"
}

$suite = Split-Path -Leaf (Split-Path -Parent $Manifest)
Write-Host "Running repeatability sweep for suite: $suite (seed=$Seed, repeats=$RepeatCount)"

for ($i = 1; $i -le $RepeatCount; $i++) {
    Write-Host "=== Repeat $i / $RepeatCount ==="
    cargo run -q -p zksem -- validate `
        --manifest $Manifest `
        --expected_dir $ExpectedDir `
        --budget_sec $BudgetSec `
        --max_tests $MaxTests `
        --seed $Seed `
        --timeout_ms $TimeoutMs

    $validate = Get-ChildItem out/validate/validate_*.json `
        | Sort-Object LastWriteTime -Descending `
        | Select-Object -First 1
    if (-not $validate) {
        throw "No validate report produced for repeat $i"
    }

    $outDir = "out/analysis/$($suite)_repeat$i"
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

$aggOut = "out/analysis/$($suite)_repeatability_$([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())"
$aggArgs = @(
    "scripts/aggregate_scalability_runs.py",
    "--input-glob", "out/analysis/$($suite)_repeat*/per_case_metrics.csv",
    "--out-dir", $aggOut
)
if ($NoPlots.IsPresent) {
    $aggArgs += "--no-plots"
}
python @aggArgs

Write-Host "Repeatability sweep complete: $aggOut"
