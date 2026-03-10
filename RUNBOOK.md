# zkSem Reproducibility Runbook

## 1. Known-Good Environment

Use these versions (or close equivalents):

- `circom`: 2.2.3
- `snarkjs`: 0.7.6
- `node`: v20.16.0+
- `rust`: stable toolchain (edition 2021 compatible)
- `python`: 3.12+ with `matplotlib` and `pandas`

Quick checks:

```powershell
circom --version
snarkjs --version
node -v
cargo --version
python --version
python -c "import matplotlib, pandas; print('ok')"
```

## 2. Single-Command Core Runs

### 2.1 Static-oriented scalability family (`SCALE-MOC`)

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_scalability_windows.ps1
```

### 2.2 Dynamic-oriented scalability family (`SCALE-DIV`)

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_scalability_windows.ps1 `
  -Manifest benchmarks/scalability_div/manifest.csv `
  -ExpectedDir benchmarks/scalability_div/expected
```

### 2.3 Bug tracker suite (all converted known bugs)

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\validate_bug_tracker_windows.ps1 `
  -Manifest benchmarks/bug_tracker/manifest.csv
```

## 3. Multi-Seed and Sweep Experiments

### 3.1 Multi-seed (mean/std error bars)

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_scalability_multiseed_windows.ps1 `
  -Manifest benchmarks/scalability/manifest.csv `
  -ExpectedDir benchmarks/scalability/expected `
  -Seeds "1,2,3,4,5,6,7,8,9,10" `
  -NoPlots
```

Run for dynamic suite:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_scalability_multiseed_windows.ps1 `
  -Manifest benchmarks/scalability_div/manifest.csv `
  -ExpectedDir benchmarks/scalability_div/expected `
  -Seeds "1,2,3,4,5,6,7,8,9,10" `
  -NoPlots
```

### 3.1b Repeatability with fixed seed (stability check)

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_scalability_repeats_windows.ps1 `
  -Manifest benchmarks/scalability/manifest.csv `
  -ExpectedDir benchmarks/scalability/expected `
  -RepeatCount 3 `
  -Seed 7 `
  -NoPlots
```

### 3.2 Budget sweep

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_scalability_param_sweep_windows.ps1 `
  -Manifest benchmarks/scalability/manifest.csv `
  -ExpectedDir benchmarks/scalability/expected `
  -SweepParam budget_sec `
  -Values "1,2,4,8" `
  -Seed 7 `
  -NoPlots
```

### 3.3 Max-tests sweep

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_scalability_param_sweep_windows.ps1 `
  -Manifest benchmarks/scalability/manifest.csv `
  -ExpectedDir benchmarks/scalability/expected `
  -SweepParam max_tests `
  -Values "8,16,32,64,128" `
  -Seed 7 `
  -NoPlots
```

## 4. Output Artifacts

- Per-run validate reports:
  - `out/validate/validate_<timestamp>.json`
  - `out/validate/validate_<timestamp>.csv`
- Per-run analysis:
  - `out/analysis/<suite>_<timestamp>/per_case_metrics.csv`
  - `out/analysis/<suite>_<timestamp>/trend_summary.csv`
  - `out/analysis/<suite>_<timestamp>/report.md`
  - `out/analysis/<suite>_<timestamp>/*.png`
- Aggregated multi-run analysis:
  - `out/analysis/*aggregate*/per_case_metrics_all_runs.csv`
  - `out/analysis/*aggregate*/per_case_metrics_agg.csv`
  - `out/analysis/*aggregate*/suite_summary.csv`
  - `out/analysis/*aggregate*/report.md`

## 5. Presentation Checklist

- Use `per_case_metrics.csv` for raw numbers.
- Use `trend_summary.csv` for slope/R2 statements.
- Use aggregate `per_case_metrics_agg.csv` for mean/std claims.
- Use PNG charts directly in slides.
- Include one reproducer path from `out/reproducers/<signature>/` per case study.
