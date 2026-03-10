param(
    [string]$Manifest = "benchmarks/manifest.csv",
    [int]$BudgetSec = 2,
    [int]$MaxTests = 12,
    [int]$Seed = 23,
    [int]$TimeoutMs = 30000,
    [string]$MetamorphicScope = "full_witness",
    [switch]$Metamorphic,
    [switch]$Minimize
)

$ErrorActionPreference = "Stop"

$repo = Split-Path -Parent $PSScriptRoot
Set-Location $repo

$manifest = $Manifest
if (-not (Test-Path $manifest)) {
    throw "Missing manifest at $manifest"
}

$cases = Import-Csv $manifest
foreach ($c in $cases) {
    $caseId = if ($c.bug_id) { $c.bug_id } elseif ($c.id) { $c.id } else { $c.name }
    $circuitPath = if ($c.path) { $c.path } else { $c.circuit_path }
    if (-not $circuitPath) {
        throw "Manifest row missing path/circuit_path for case $caseId"
    }
    Write-Host "=== $caseId ==="
    $args = @(
        "run", "-q", "-p", "zksem", "--",
        "fuzz",
        "--circuit", $circuitPath,
        "--budget_sec", $BudgetSec,
        "--seed", $Seed,
        "--max_tests", $MaxTests,
        "--timeout_ms", $TimeoutMs
    )
    if ($c.schema_path) {
        $args += @("--input", $c.schema_path)
    }
    if ($Metamorphic.IsPresent) {
        $args += @("--metamorphic", "--metamorphic_scope", $MetamorphicScope)
    }
    if ($Minimize.IsPresent) {
        $args += "--minimize"
    }
    cargo @args
}

Write-Host ("Known-bug sweep completed for manifest: {0}" -f $manifest)
