# Known Bug Targets

This folder contains Circom-equivalent benchmark cases aligned to the ZK bug tracker taxonomy.

Layout:
- `benchmarks/known_bugs/circuits/` bug-focused circuits
- `benchmarks/known_bugs/schemas/` input schemas used by `zksem fuzz`
- `benchmarks/known_bugs/manifest.csv` runnable case list

Covered categories:
- `assigned_not_constrained`
- `mismatching_bit_lengths`
- `missing_output_check`
- `unused_public_input`
- `arithmetic_overflow_underflow`

Run all known bugs on Windows:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_known_bugs_windows.ps1 -Manifest benchmarks/known_bugs/manifest.csv -Metamorphic -MetamorphicScope full_witness -Minimize -TimeoutMs 30000
```

Each run appends JSONL rows to `out/logs/zksem_<date>.jsonl`, writes per-run summaries to `out/logs/summary_<hash>_<seed>_<ts>.json`, appends aggregate CSV rows to `out/logs/fuzz_run_summaries.csv`, and writes reproducible artifacts to `out/reproducers/<signature>/`.

To execute pass/fail assertions against expected detections, run:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\validate_bug_tracker_windows.ps1 -Metamorphic -MetamorphicScope full_witness
```

`-MetamorphicScope` supports:
- `pass_fail`
- `public_io`
- `full_witness`

For metamorphic-only scoring during validate:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\validate_bug_tracker_windows.ps1 -Metamorphic -MetamorphicScope public_io -MetamorphicOnly
```

In this mode, non-metamorphic expected tokens are ignored. Cases without required metamorphic expected tokens pass when all observed metamorphic findings are optional.
