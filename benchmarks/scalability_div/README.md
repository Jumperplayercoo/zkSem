# Scalability Division Suite

This suite provides a dynamic-fuzzing-oriented protocol family:

- `SCALE-DIV-00`: clean baseline (no division relation checks)
- `SCALE-DIV-01` ... `SCALE-DIV-10`: increasing count of division-relation bug instances

Each bug instance models a missing divisor guard pattern with relation-only checking:

```
quo_i * den_i === num_i
```

No `den_i != 0` enforcement is added.

Run validate:

```powershell
cargo run -q -p zksem -- validate --manifest benchmarks/scalability_div/manifest.csv --expected_dir benchmarks/scalability_div/expected --budget_sec 2 --max_tests 64 --seed 7 --timeout_ms 30000
```

Run analysis:

```powershell
python .\scripts\analyze_scalability.py --manifest benchmarks/scalability_div/manifest.csv --validate-report out\validate\validate_<timestamp>.json
```

Multi-seed aggregation:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_scalability_multiseed_windows.ps1 `
  -Manifest benchmarks/scalability_div/manifest.csv `
  -ExpectedDir benchmarks/scalability_div/expected `
  -Seeds "1,2,3,4,5,6,7,8,9,10" `
  -NoPlots
```
