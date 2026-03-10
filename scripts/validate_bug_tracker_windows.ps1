param(
    [string]$Manifest = "benchmarks/bug_tracker/manifest.csv",
    [int]$BudgetSec = 2,
    [int]$MaxTests = 16,
    [int]$Seed = 23,
    [int]$TimeoutMs = 30000,
    [string]$ExpectedDir = "benchmarks/bug_tracker/expected",
    [string]$MetamorphicScope = "full_witness",
    [switch]$Metamorphic,
    [switch]$Minimize,
    [switch]$MetamorphicOnly
)

$ErrorActionPreference = "Stop"

$repo = Split-Path -Parent $PSScriptRoot
Set-Location $repo

$manifest = $Manifest
$expectedDir = $ExpectedDir

if (-not (Test-Path $manifest)) {
    throw "Missing manifest at $manifest"
}
if (-not (Test-Path $expectedDir)) {
    throw "Missing expected dir at $expectedDir"
}
if ($MetamorphicOnly.IsPresent -and -not $Metamorphic.IsPresent) {
    throw "-MetamorphicOnly requires -Metamorphic."
}
if ($MetamorphicOnly.IsPresent) {
    Write-Host "MetamorphicOnly mode enabled; cases without required metamorphic expectations may only produce optional metamorphic findings." -ForegroundColor Yellow
}

$args = @(
    "run", "-q", "-p", "zksem", "--",
    "validate",
    "--manifest", $manifest,
    "--expected_dir", $expectedDir,
    "--budget_sec", $BudgetSec,
    "--seed", $Seed,
    "--max_tests", $MaxTests,
    "--timeout_ms", $TimeoutMs
)
if ($Metamorphic.IsPresent) {
    $args += @("--metamorphic", "--metamorphic_scope", $MetamorphicScope)
}
if ($Minimize.IsPresent) {
    $args += "--minimize"
}
if ($MetamorphicOnly.IsPresent) {
    $args += "--metamorphic_only"
}

cargo @args
