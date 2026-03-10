# Scalability Suite

This suite contains a single protocol family with an explicit bug-count gradient:

- `SCALE-MOC-00`: clean baseline (0 unchecked comparator outputs, expected 0 failures)
- `SCALE-MOC-01` ... `SCALE-MOC-10`: same structure, increasing unchecked comparator outputs

The suite is designed for trend and scalability charts:

- time to detect all unique failures
- total run time
- tests/sec and failures/sec
- static findings vs bug count
- stage timing (compile/witness/check)

Run everything (validate + metrics + charts):

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_scalability_windows.ps1
```

Manual validate only:

```powershell
cargo run -q -p zksem -- validate --manifest benchmarks/scalability/manifest.csv --expected_dir benchmarks/scalability/expected --budget_sec 2 --max_tests 64 --seed 7 --timeout_ms 30000
```

Manual analysis from an existing validate report:

```powershell
python .\scripts\analyze_scalability.py --manifest benchmarks/scalability/manifest.csv --validate-report out\validate\validate_<timestamp>.json
```

Multi-seed aggregation (mean/std + error bars):

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_scalability_multiseed_windows.ps1 `
  -Manifest benchmarks/scalability/manifest.csv `
  -ExpectedDir benchmarks/scalability/expected `
  -Seeds "1,2,3,4,5,6,7,8,9,10" `
  -NoPlots
```

Outputs are written to:

- `out/analysis/scalability_<timestamp>/per_case_metrics.csv`
- `out/analysis/scalability_<timestamp>/trend_summary.csv`
- `out/analysis/scalability_<timestamp>/aggregate.json`
- `out/analysis/scalability_<timestamp>/report.md`
- `out/analysis/scalability_<timestamp>/*.png`
