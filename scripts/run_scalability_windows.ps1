param(
    [string]$Manifest = "benchmarks/scalability/manifest.csv",
    [string]$ExpectedDir = "benchmarks/scalability/expected",
    [int]$BudgetSec = 2,
    [int]$MaxTests = 64,
    [int]$Seed = 7,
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

Write-Host "Running scalability validate sweep..."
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
    throw "No validate report found under out/validate"
}

$args = @(
    "scripts/analyze_scalability.py",
    "--manifest", $Manifest,
    "--validate-report", $validate.FullName
)
if ($NoPlots.IsPresent) {
    $args += "--no-plots"
}

Write-Host "Generating metrics and charts..."
python @args

Write-Host "Done. Latest validate report: $($validate.FullName)"
