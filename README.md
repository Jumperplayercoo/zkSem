# zkSem

`zkSem` is a Circom-focused semantic fuzzing tool for zero-knowledge circuits.

Core pipeline per test:
1. Compile circuit (`circom --r1cs --wasm --sym`)
2. Generate witness (`node generate_witness.js`)
3. Check constraints (`snarkjs wtns check`)
4. Optionally run metamorphic variants and compare behavior/witnesses

## Main Commands

Run fuzzing on one circuit:

```powershell
cargo run -q -p zksem -- fuzz `
  --circuit benchmarks/known_bugs/circuits/assigned_not_constrained_mul_bug.circom `
  --input benchmarks/known_bugs/schemas/abc_small.json `
  --budget_sec 10 `
  --max_tests 200 `
  --seed 23 `
  --timeout_ms 30000 `
  --metamorphic `
  --metamorphic_scope full_witness `
  --minimize
```

Run bug-tracker validation suite:

```powershell
cargo run -q -p zksem -- validate `
  --manifest benchmarks/bug_tracker/manifest.csv `
  --expected_dir benchmarks/bug_tracker/expected `
  --budget_sec 2 `
  --max_tests 16 `
  --seed 23 `
  --timeout_ms 30000 `
  --metamorphic `
  --metamorphic_scope full_witness `
  --metamorphic_only
```

Windows helper scripts:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_known_bugs_windows.ps1 -Metamorphic -Minimize
powershell -ExecutionPolicy Bypass -File .\scripts\run_known_bugs_windows.ps1 -Manifest benchmarks/known_bugs/manifest.csv -Metamorphic -Minimize
powershell -ExecutionPolicy Bypass -File .\scripts\validate_bug_tracker_windows.ps1 -Manifest benchmarks/bug_tracker/manifest.csv -Metamorphic -Minimize
powershell -ExecutionPolicy Bypass -File .\scripts\run_scalability_windows.ps1
powershell -ExecutionPolicy Bypass -File .\scripts\run_scalability_windows.ps1 -Manifest benchmarks/scalability_div/manifest.csv -ExpectedDir benchmarks/scalability_div/expected
powershell -ExecutionPolicy Bypass -File .\scripts\run_scalability_multiseed_windows.ps1 -Manifest benchmarks/scalability/manifest.csv -ExpectedDir benchmarks/scalability/expected -Seeds 1,2,3,4,5,6,7,8,9,10 -NoPlots
powershell -ExecutionPolicy Bypass -File .\scripts\run_scalability_multiseed_windows.ps1 -Manifest benchmarks/scalability_div/manifest.csv -ExpectedDir benchmarks/scalability_div/expected -Seeds "1,2,3,4,5,6,7,8,9,10" -NoPlots
powershell -ExecutionPolicy Bypass -File .\scripts\run_scalability_param_sweep_windows.ps1 -Manifest benchmarks/scalability/manifest.csv -ExpectedDir benchmarks/scalability/expected -SweepParam budget_sec -Values "1,2,4,8" -NoPlots
powershell -ExecutionPolicy Bypass -File .\scripts\run_scalability_repeats_windows.ps1 -Manifest benchmarks/scalability/manifest.csv -ExpectedDir benchmarks/scalability/expected -RepeatCount 3 -Seed 7 -NoPlots
python .\scripts\aggregate_scalability_runs.py --input-glob "out/analysis/scalability_seed*/per_case_metrics.csv"
```

See `RUNBOOK.md` for full reproducibility and experiment workflows.
See `docs/CASE_STUDIES.md` for demo-ready bug case studies and `docs/RESULTS_TABLE_TEMPLATE.csv` for report tables.

## Output Layout

- `out/logs/zksem_YYYYMMDD.jsonl`: per-test JSONL rows
- `out/logs/summary_<hash>_<seed>_<ts>.json`: per-run summary
- `out/logs/fuzz_run_summaries.csv`: aggregate run summaries
- `out/reproducers/<signature>/`: deterministic reproducer artifacts
- `out/validate/validate_<ts>.json|csv`: validation pass/fail reports, including required/optional/observed token breakdown

## Notes

- Stage timeout is enforced for compile/witness/check/export steps via `--timeout_ms`.
- Failure signatures normalize noisy temp paths for stable deduping.
- Metamorphic oracle detects:
  - one-pass/one-fail divergences
  - witness mismatches when both variants pass
- `--metamorphic_scope` options:
  - `pass_fail`: detect only one-pass/one-fail divergences
  - `public_io`: compare only public interface witness prefix (`1 + nOutputs + nPublicInputs`)
  - `full_witness`: also compare full witness vectors when both runs pass
- `--metamorphic_only` (validate only): restricts expected-token matching to metamorphic findings.
  Non-metamorphic expected tokens are ignored in this mode.
  If a case has no required metamorphic tokens, validation passes when all observed metamorphic findings are optional.
