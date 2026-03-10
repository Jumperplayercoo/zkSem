# Case Studies (Demo-Ready)

Use these as 1-slide case studies with one-command reproduction.

## 1) Missing Bit-Length Guard (`DF-01`)

- Circuit: `benchmarks/bug_tracker/circuits/range_proof_like_no_num2bits_bug.circom`
- Category: `mismatching_bit_lengths`
- Expected detection: `StaticFinding:mismatching_bit_lengths`

Run:

```powershell
cargo run -q -p zksem -- fuzz --circuit benchmarks/bug_tracker/circuits/range_proof_like_no_num2bits_bug.circom --input benchmarks/bug_tracker/schemas/range_proof_like_schema.json --budget_sec 2 --max_tests 16 --seed 23 --timeout_ms 30000
```

## 2) Assigned-But-Not-Constrained (`MIMC-01`)

- Circuit: `benchmarks/bug_tracker/circuits/assigned_not_constrained_mul_bug.circom`
- Category: `assigned_not_constrained`
- Expected detection: `StaticFinding:assigned_not_constrained`

Run:

```powershell
cargo run -q -p zksem -- fuzz --circuit benchmarks/bug_tracker/circuits/assigned_not_constrained_mul_bug.circom --input benchmarks/bug_tracker/schemas/abc_small.json --budget_sec 2 --max_tests 16 --seed 23 --timeout_ms 30000
```

## 3) Missing Output Check (`PAIR-01`)

- Circuit: `benchmarks/bug_tracker/circuits/comparator_output_ignored_bug.circom`
- Category: `missing_output_check`
- Expected detection: `StaticFinding:missing_output_check`

## 4) Clean Control (`CLEAN-01`)

- Circuit: `benchmarks/bug_tracker/circuits/clean_baseline_no_failures.circom`
- Expected: `0 unique failures`

Run:

```powershell
cargo run -q -p zksem -- fuzz --circuit benchmarks/bug_tracker/circuits/clean_baseline_no_failures.circom --input benchmarks/bug_tracker/schemas/xy_schema.json --budget_sec 2 --max_tests 16 --seed 31 --timeout_ms 30000
```

## 5) Dynamic Scalability Family (`SCALE-DIV-*`)

- Suite: `benchmarks/scalability_div/manifest.csv`
- Goal: measure dynamic fuzz behavior as bug count increases.

Run:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_scalability_windows.ps1 -Manifest benchmarks/scalability_div/manifest.csv -ExpectedDir benchmarks/scalability_div/expected
```

## Reproducer Folders

All unique findings are written to:

- `out/reproducers/<failure_signature>/`

Each folder includes:

- `circuit.circom`
- `input.json`
- `run.ps1`
- `README.txt`
