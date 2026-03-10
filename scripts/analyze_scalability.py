#!/usr/bin/env python3
from __future__ import annotations

import argparse
import csv
import json
import math
import sys
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path
from typing import Any


@dataclass
class TrendFit:
    slope: float
    intercept: float
    r2: float
    n: int


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Build presentable scalability metrics and charts from zkSem validate output."
    )
    parser.add_argument(
        "--manifest",
        default="benchmarks/scalability/manifest.csv",
        help="Scalability manifest CSV path.",
    )
    parser.add_argument(
        "--validate-report",
        default="",
        help="validate_*.json path. If omitted, newest out/validate/validate_*.json is used.",
    )
    parser.add_argument(
        "--out-dir",
        default="",
        help="Output directory. Default: out/analysis/scalability_<unixms>",
    )
    parser.add_argument(
        "--no-plots",
        action="store_true",
        help="Skip PNG chart generation.",
    )
    return parser.parse_args()


def parse_timestamp(ts: str) -> datetime:
    return datetime.fromisoformat(ts.replace("Z", "+00:00"))


def load_json(path: Path) -> dict[str, Any]:
    with path.open("r", encoding="utf-8") as f:
        return json.load(f)


def newest_validate_report(root: Path) -> Path:
    validate_dir = root / "out" / "validate"
    candidates = sorted(validate_dir.glob("validate_*.json"), key=lambda p: p.stat().st_mtime)
    if not candidates:
        raise FileNotFoundError(f"No validate reports found in {validate_dir}")
    return candidates[-1]


def linear_fit(xs: list[float], ys: list[float]) -> TrendFit | None:
    if len(xs) != len(ys) or len(xs) < 2:
        return None
    n = float(len(xs))
    sum_x = sum(xs)
    sum_y = sum(ys)
    sum_xx = sum(x * x for x in xs)
    sum_xy = sum(x * y for x, y in zip(xs, ys))
    denom = n * sum_xx - sum_x * sum_x
    if denom == 0:
        return None
    slope = (n * sum_xy - sum_x * sum_y) / denom
    intercept = (sum_y - slope * sum_x) / n
    mean_y = sum_y / n
    ss_tot = sum((y - mean_y) ** 2 for y in ys)
    ss_res = sum((y - (slope * x + intercept)) ** 2 for x, y in zip(xs, ys))
    r2 = 1.0 if ss_tot == 0 else 1.0 - (ss_res / ss_tot)
    return TrendFit(slope=slope, intercept=intercept, r2=r2, n=int(n))


def outcome_type(row: dict[str, Any]) -> str:
    outcome = row.get("outcome")
    if not isinstance(outcome, dict) or not outcome:
        return "Unknown"
    return next(iter(outcome.keys()))


def parse_jsonl(path: Path) -> list[dict[str, Any]]:
    rows: list[dict[str, Any]] = []
    with path.open("r", encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            rows.append(json.loads(line))
    return rows


def select_run_rows(
    all_rows: list[dict[str, Any]],
    circuit_hash: str,
    seed: int,
    summary_ts: datetime,
    expected_rows: int,
) -> list[dict[str, Any]]:
    matched = [
        r
        for r in all_rows
        if r.get("circuit_hash") == circuit_hash
        and int(r.get("seed", -1)) == int(seed)
        and parse_timestamp(str(r.get("timestamp", "1970-01-01T00:00:00Z"))) <= summary_ts
    ]
    matched.sort(key=lambda r: parse_timestamp(str(r.get("timestamp", "1970-01-01T00:00:00Z"))))
    if expected_rows > 0 and len(matched) >= expected_rows:
        matched = matched[-expected_rows:]
    return matched


def safe_rate(numer: float, denom_ms: float) -> float:
    if denom_ms <= 0:
        return 0.0
    return numer / (denom_ms / 1000.0)


def maybe_float(value: Any) -> float | None:
    if value is None:
        return None
    if isinstance(value, (int, float)):
        return float(value)
    try:
        return float(value)
    except Exception:
        return None


def write_csv(path: Path, rows: list[dict[str, Any]], headers: list[str]) -> None:
    with path.open("w", encoding="utf-8", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=headers)
        writer.writeheader()
        for row in rows:
            writer.writerow(row)


def ensure_matplotlib():
    try:
        import matplotlib.pyplot as plt  # type: ignore
    except Exception:
        return None
    return plt


def render_plots(
    out_dir: Path,
    metrics: list[dict[str, Any]],
    no_plots: bool,
) -> list[str]:
    if no_plots:
        return []
    plt = ensure_matplotlib()
    if plt is None:
        print(
            "plot_warning=matplotlib_not_available (CSV/JSON artifacts were still generated)",
            file=sys.stderr,
        )
        return []

    ordered = sorted(metrics, key=lambda r: int(r["bug_count"]))
    xs = [int(r["bug_count"]) for r in ordered]
    ys_unique = [float(r["unique_failure_signatures"]) for r in ordered]
    ys_dur = [float(r["duration_ms"]) for r in ordered]
    ys_all = [float(r["time_to_all_unique_failures_runtime_ms"]) for r in ordered]
    ys_tps = [float(r["tests_per_sec"]) for r in ordered]
    ys_static = [float(r["static_findings"]) for r in ordered]
    ys_static_unique = [float(r["static_unique_failure_signatures"]) for r in ordered]
    ys_dynamic_unique = [float(r["dynamic_unique_failure_signatures"]) for r in ordered]
    ys_overhead_frac = [float(r["fuzz_engine_overhead_fraction"]) for r in ordered]
    ys_compile = [float(r["compile_time_ms_sum"]) for r in ordered]
    ys_witness = [float(r["witness_time_ms_sum"]) for r in ordered]
    ys_check = [float(r["check_time_ms_sum"]) for r in ordered]

    paths: list[str] = []

    def save_line(y: list[float], title: str, ylabel: str, fname: str) -> None:
        fig, ax = plt.subplots(figsize=(8, 5))
        ax.plot(xs, y, marker="o")
        ax.set_xlabel("Bug Count")
        ax.set_ylabel(ylabel)
        ax.set_title(title)
        ax.grid(True, alpha=0.3)
        out = out_dir / fname
        fig.tight_layout()
        fig.savefig(out, dpi=160)
        plt.close(fig)
        paths.append(str(out))

    save_line(
        ys_unique,
        "Unique Failure Signatures vs Bug Count",
        "Unique Failure Signatures",
        "unique_failures_vs_bug_count.png",
    )
    save_line(
        ys_all,
        "Time to Catch All Unique Failures vs Bug Count (runtime ms)",
        "Milliseconds",
        "time_to_all_unique_failures_runtime_vs_bug_count.png",
    )
    save_line(
        ys_dur,
        "Total Run Duration vs Bug Count",
        "Milliseconds",
        "duration_vs_bug_count.png",
    )
    save_line(
        ys_tps,
        "Throughput (Tests/sec) vs Bug Count",
        "Tests per Second",
        "tests_per_sec_vs_bug_count.png",
    )
    save_line(
        ys_static,
        "Static Findings vs Bug Count",
        "Static Findings",
        "static_findings_vs_bug_count.png",
    )
    save_line(
        ys_overhead_frac,
        "Fuzz Engine Overhead Fraction vs Bug Count",
        "Overhead Fraction",
        "overhead_fraction_vs_bug_count.png",
    )

    fig, ax = plt.subplots(figsize=(9, 5))
    ax.bar(xs, ys_compile, label="Compile ms")
    ax.bar(xs, ys_witness, bottom=ys_compile, label="Witness ms")
    stacked = [c + w for c, w in zip(ys_compile, ys_witness)]
    ax.bar(xs, ys_check, bottom=stacked, label="Check ms")
    ax.set_xlabel("Bug Count")
    ax.set_ylabel("Milliseconds")
    ax.set_title("Stage Time Composition vs Bug Count")
    ax.grid(True, alpha=0.3, axis="y")
    ax.legend()
    out = out_dir / "stage_time_stack_vs_bug_count.png"
    fig.tight_layout()
    fig.savefig(out, dpi=160)
    plt.close(fig)
    paths.append(str(out))

    fig, ax = plt.subplots(figsize=(9, 5))
    ax.bar(xs, ys_static_unique, label="Static unique signatures")
    ax.bar(xs, ys_dynamic_unique, bottom=ys_static_unique, label="Dynamic unique signatures")
    ax.set_xlabel("Bug Count")
    ax.set_ylabel("Unique Failure Signatures")
    ax.set_title("Static vs Dynamic Unique Signatures")
    ax.grid(True, alpha=0.3, axis="y")
    ax.legend()
    out = out_dir / "static_dynamic_unique_stack_vs_bug_count.png"
    fig.tight_layout()
    fig.savefig(out, dpi=160)
    plt.close(fig)
    paths.append(str(out))

    return paths


def write_report_md(
    out_dir: Path,
    validate_path: Path,
    metrics: list[dict[str, Any]],
    trend_rows: list[dict[str, Any]],
    charts: list[str],
) -> None:
    ordered = sorted(metrics, key=lambda r: int(r["bug_count"]))
    lines: list[str] = []
    lines.append("# zkSem Scalability Report")
    lines.append("")
    lines.append(f"- validate report: `{validate_path}`")
    lines.append(f"- cases: `{len(metrics)}`")
    lines.append("")
    lines.append("## Per-Case Metrics")
    lines.append("")
    lines.append(
        "| id | bug_count | unique_failures | duration_ms | time_to_all_unique_failures_runtime_ms | tests_per_sec |"
    )
    lines.append("|---|---:|---:|---:|---:|---:|")
    for row in ordered:
        lines.append(
            "| {id} | {bug_count} | {unique_failure_signatures} | {duration_ms} | {time_to_all_unique_failures_runtime_ms} | {tests_per_sec:.3f} |".format(
                **row
            )
        )
    lines.append("")
    lines.append("## Trend Fits")
    lines.append("")
    lines.append("| metric | slope | intercept | r2 | n |")
    lines.append("|---|---:|---:|---:|---:|")
    for row in trend_rows:
        lines.append(
            f"| {row['metric']} | {row['slope']:.6f} | {row['intercept']:.6f} | {row['r2']:.6f} | {row['n']} |"
        )
    lines.append("")
    if charts:
        lines.append("## Charts")
        lines.append("")
        for chart in charts:
            p = Path(chart)
            lines.append(f"### {p.name}")
            lines.append("")
            lines.append(f"![{p.name}]({p.name})")
            lines.append("")

    (out_dir / "report.md").write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> int:
    args = parse_args()
    repo_root = Path.cwd()

    manifest_path = (repo_root / args.manifest).resolve()
    if not manifest_path.exists():
        raise FileNotFoundError(f"Manifest not found: {manifest_path}")

    validate_path = (
        (repo_root / args.validate_report).resolve()
        if args.validate_report
        else newest_validate_report(repo_root)
    )
    if not validate_path.exists():
        raise FileNotFoundError(f"Validate report not found: {validate_path}")

    validate = load_json(validate_path)
    manifest_rows: dict[str, dict[str, str]] = {}
    with manifest_path.open("r", encoding="utf-8", newline="") as f:
        reader = csv.DictReader(f)
        for row in reader:
            case_id = row.get("id", "").strip()
            if case_id:
                manifest_rows[case_id] = row

    out_dir = (
        (repo_root / args.out_dir).resolve()
        if args.out_dir
        else (
            repo_root
            / "out"
            / "analysis"
            / f"{manifest_path.parent.name}_{int(datetime.now().timestamp()*1000)}"
        )
    )
    out_dir.mkdir(parents=True, exist_ok=True)

    log_cache: dict[Path, list[dict[str, Any]]] = {}
    metrics: list[dict[str, Any]] = []

    for case in validate.get("case_reports", []):
        case_id = str(case.get("id", ""))
        summary_rel = str(case.get("summary_path", ""))
        if not summary_rel:
            continue
        summary_path = (repo_root / Path(summary_rel)).resolve()
        summary = load_json(summary_path)
        summary_ts = parse_timestamp(str(summary.get("timestamp")))
        seed = int(summary.get("seed", 0))
        circuit_hash = str(summary.get("circuit_hash", ""))

        expected_rows = (
            int(summary.get("tests_attempted", 0))
            + int(summary.get("static_findings", 0))
            + int(summary.get("metamorphic_mismatch_count", 0))
        )
        log_rel = str(summary.get("log_path", ""))
        log_path = (repo_root / Path(log_rel)).resolve()
        if log_path not in log_cache:
            log_cache[log_path] = parse_jsonl(log_path)
        run_rows = select_run_rows(
            log_cache[log_path], circuit_hash, seed, summary_ts, expected_rows
        )

        cumulative = 0
        first_any_runtime: int | None = None
        first_dynamic_runtime: int | None = None
        all_unique_runtime: int | None = None
        first_any_wall: int | None = None
        first_dynamic_wall: int | None = None
        all_unique_wall: int | None = None
        unique_target = int(summary.get("unique_failure_signatures", 0))
        seen_sigs: set[str] = set()
        static_sigs: set[str] = set()
        dynamic_sigs: set[str] = set()
        compile_sum = 0
        witness_sum = 0
        check_sum = 0
        start_ts: datetime | None = None

        for row in run_rows:
            row_ts = parse_timestamp(str(row.get("timestamp", "1970-01-01T00:00:00Z")))
            if start_ts is None:
                start_ts = row_ts
            elapsed_wall = int((row_ts - start_ts).total_seconds() * 1000.0)

            timing = row.get("timing_ms", {}) if isinstance(row.get("timing_ms"), dict) else {}
            compile_sum += int(timing.get("compile_ms", 0) or 0)
            witness_sum += int(timing.get("witness_ms", 0) or 0)
            check_sum += int(timing.get("check_ms", 0) or 0)
            total_ms = int(timing.get("total_ms", 0) or 0)
            cumulative += total_ms

            sig = row.get("failure_signature")
            typ = outcome_type(row)
            dynamic_types = {
                "CompileFail",
                "WitnessFail",
                "ConstraintFail",
                "Timeout",
                "MetamorphicMismatch",
            }

            if sig and first_any_runtime is None:
                first_any_runtime = cumulative
                first_any_wall = elapsed_wall
            if typ in dynamic_types and first_dynamic_runtime is None:
                first_dynamic_runtime = cumulative
                first_dynamic_wall = elapsed_wall
            if isinstance(sig, str) and sig:
                seen_sigs.add(sig)
                if typ == "StaticFinding":
                    static_sigs.add(sig)
                elif typ in dynamic_types:
                    dynamic_sigs.add(sig)
            if all_unique_runtime is None and unique_target > 0 and len(seen_sigs) >= unique_target:
                all_unique_runtime = cumulative
                all_unique_wall = elapsed_wall

        if unique_target == 0:
            all_unique_runtime = 0
            all_unique_wall = 0

        duration_ms = int(summary.get("duration_ms", 0))
        tests_attempted = int(summary.get("tests_attempted", 0))
        unique_fails = int(summary.get("unique_failure_signatures", 0))
        stage_sum_ms = compile_sum + witness_sum + check_sum
        fuzz_engine_overhead_ms = max(0, duration_ms - stage_sum_ms)
        fuzz_engine_overhead_fraction = (
            0.0 if duration_ms <= 0 else float(fuzz_engine_overhead_ms) / float(duration_ms)
        )
        manifest_row = manifest_rows.get(case_id, {})
        bug_count = int(manifest_row.get("bug_count", "0") or 0)

        metric_row: dict[str, Any] = {
            "id": case_id,
            "bug_count": bug_count,
            "category": manifest_row.get("category", case.get("category", "")),
            "passed": bool(case.get("passed", False)),
            "tests_attempted": tests_attempted,
            "static_findings": int(summary.get("static_findings", 0)),
            "pass_count": int(summary.get("pass_count", 0)),
            "timeout_count": int(summary.get("timeout_count", 0)),
            "compile_fail_count": int(summary.get("compile_fail_count", 0)),
            "witness_fail_count": int(summary.get("witness_fail_count", 0)),
            "constraint_fail_count": int(summary.get("constraint_fail_count", 0)),
            "metamorphic_mismatch_count": int(summary.get("metamorphic_mismatch_count", 0)),
            "unique_failure_signatures": unique_fails,
            "static_unique_failure_signatures": len(static_sigs),
            "dynamic_unique_failure_signatures": len(dynamic_sigs),
            "duration_ms": duration_ms,
            "tests_per_sec": safe_rate(float(tests_attempted), float(duration_ms)),
            "unique_failures_per_sec": safe_rate(float(unique_fails), float(duration_ms)),
            "avg_ms_per_test": 0.0 if tests_attempted == 0 else duration_ms / tests_attempted,
            "time_to_first_failure_ms": first_any_wall if first_any_wall is not None else -1,
            "time_to_first_dynamic_failure_ms": first_dynamic_wall if first_dynamic_wall is not None else -1,
            "time_to_all_unique_failures_ms": all_unique_wall if all_unique_wall is not None else -1,
            "time_to_first_failure_runtime_ms": first_any_runtime if first_any_runtime is not None else -1,
            "time_to_first_dynamic_failure_runtime_ms": first_dynamic_runtime if first_dynamic_runtime is not None else -1,
            "time_to_all_unique_failures_runtime_ms": all_unique_runtime if all_unique_runtime is not None else -1,
            "compile_time_ms_sum": compile_sum,
            "witness_time_ms_sum": witness_sum,
            "check_time_ms_sum": check_sum,
            "stage_time_ms_sum": stage_sum_ms,
            "fuzz_engine_overhead_ms": fuzz_engine_overhead_ms,
            "fuzz_engine_overhead_fraction": fuzz_engine_overhead_fraction,
            "run_rows_matched": len(run_rows),
            "summary_path": str(summary_path),
            "log_path": str(log_path),
        }
        metrics.append(metric_row)

    metrics.sort(key=lambda r: int(r["bug_count"]))
    per_case_csv = out_dir / "per_case_metrics.csv"
    metric_headers = [
        "id",
        "bug_count",
        "category",
        "passed",
        "tests_attempted",
        "static_findings",
        "pass_count",
        "timeout_count",
        "compile_fail_count",
        "witness_fail_count",
        "constraint_fail_count",
        "metamorphic_mismatch_count",
        "unique_failure_signatures",
        "static_unique_failure_signatures",
        "dynamic_unique_failure_signatures",
        "duration_ms",
        "tests_per_sec",
        "unique_failures_per_sec",
        "avg_ms_per_test",
        "time_to_first_failure_ms",
        "time_to_first_dynamic_failure_ms",
        "time_to_all_unique_failures_ms",
        "time_to_first_failure_runtime_ms",
        "time_to_first_dynamic_failure_runtime_ms",
        "time_to_all_unique_failures_runtime_ms",
        "compile_time_ms_sum",
        "witness_time_ms_sum",
        "check_time_ms_sum",
        "stage_time_ms_sum",
        "fuzz_engine_overhead_ms",
        "fuzz_engine_overhead_fraction",
        "run_rows_matched",
        "summary_path",
        "log_path",
    ]
    write_csv(per_case_csv, metrics, metric_headers)

    trend_rows: list[dict[str, Any]] = []
    x = [float(r["bug_count"]) for r in metrics]
    trend_metrics = [
        "unique_failure_signatures",
        "time_to_all_unique_failures_ms",
        "time_to_all_unique_failures_runtime_ms",
        "duration_ms",
        "tests_per_sec",
        "static_findings",
        "dynamic_unique_failure_signatures",
        "fuzz_engine_overhead_fraction",
    ]
    for metric_name in trend_metrics:
        y_raw = [maybe_float(r.get(metric_name)) for r in metrics]
        filtered = [(xx, yy) for xx, yy in zip(x, y_raw) if yy is not None and not math.isnan(yy)]
        if len(filtered) < 2:
            continue
        xs = [p[0] for p in filtered]
        ys = [p[1] for p in filtered]
        fit = linear_fit(xs, ys)
        if fit is None:
            continue
        trend_rows.append(
            {
                "metric": metric_name,
                "slope": fit.slope,
                "intercept": fit.intercept,
                "r2": fit.r2,
                "n": fit.n,
            }
        )

    trend_csv = out_dir / "trend_summary.csv"
    write_csv(trend_csv, trend_rows, ["metric", "slope", "intercept", "r2", "n"])

    charts = render_plots(out_dir, metrics, args.no_plots)

    aggregate = {
        "timestamp": datetime.now(timezone.utc).isoformat().replace("+00:00", "Z"),
        "manifest": str(manifest_path),
        "validate_report": str(validate_path),
        "cases": len(metrics),
        "plots_generated": len(charts),
        "plot_files": charts,
    }
    (out_dir / "aggregate.json").write_text(
        json.dumps(aggregate, indent=2) + "\n", encoding="utf-8"
    )
    write_report_md(out_dir, validate_path, metrics, trend_rows, charts)

    print(f"analysis_dir={out_dir}")
    print(f"per_case_csv={per_case_csv}")
    print(f"trend_csv={trend_csv}")
    if charts:
        print("charts=" + ",".join(charts))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
