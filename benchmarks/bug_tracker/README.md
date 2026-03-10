# Bug Tracker Validation Suite

This suite maps Circom benchmark cases to the zk bug taxonomy used by `zkSem`.

Structure:
- `benchmarks/bug_tracker/manifest.csv`: validation case list.
- `benchmarks/bug_tracker/expected/*.json`: required detections per case.
- `benchmarks/bug_tracker/circuits/*.circom`: case circuits.
- `benchmarks/bug_tracker/schemas/*.json`: case schemas.
- `benchmarks/bug_tracker/CONVERSION_NOTES.md`: source-to-analog mapping and scope notes.

Run validation:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\validate_bug_tracker_windows.ps1 -Metamorphic -Minimize
```

The command writes:
- `out/validate/validate_<timestamp>.json`
- `out/validate/validate_<timestamp>.csv`

Current suite size: 32 cases.
