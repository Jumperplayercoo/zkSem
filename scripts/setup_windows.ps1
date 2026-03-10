$ErrorActionPreference = "Stop"

function Get-SemVer([string]$raw) {
    if ($null -eq $raw) {
        return $null
    }
    if ($raw -match '(\d+)\.(\d+)\.(\d+)') {
        return [Version]::new([int]$Matches[1], [int]$Matches[2], [int]$Matches[3])
    }
    if ($raw -match '(\d+)\.(\d+)') {
        return [Version]::new([int]$Matches[1], [int]$Matches[2], 0)
    }
    return $null
}

function Assert-MinVersion([string]$toolName, [string]$rawVersion, [Version]$minVersion) {
    $parsed = Get-SemVer $rawVersion
    if ($null -eq $parsed) {
        throw "Could not parse $toolName version from: $rawVersion"
    }
    if ($parsed -lt $minVersion) {
        throw "$toolName version $parsed is below required minimum $minVersion"
    }
    Write-Host ("{0}: {1} (>= {2})" -f $toolName, $parsed, $minVersion)
}

Write-Host "Checking toolchain..."

$circomRaw = (circom --version | Out-String).Trim()
$nodeRaw = (node -v | Out-String).Trim()
$npmRaw = (npm -v | Out-String).Trim()
$snarkjsRaw = (cmd /c snarkjs --version | Out-String).Trim()

Assert-MinVersion "circom" $circomRaw ([Version]::new(2, 1, 0))
Assert-MinVersion "node" $nodeRaw ([Version]::new(18, 0, 0))
Assert-MinVersion "npm" $npmRaw ([Version]::new(9, 0, 0))
Assert-MinVersion "snarkjs" $snarkjsRaw ([Version]::new(0, 7, 0))

Write-Host "OK"
