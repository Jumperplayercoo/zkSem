#!/usr/bin/env python3
from __future__ import annotations

import argparse
import csv
import glob
import math
import statistics
from collections import defaultdict
from datetime import datetime
from pathlib import Path
from typing import Any


NUMERIC_METRICS = [
    "duration_ms",
    "time_to_first_failure_ms",
    "time_to_all_unique_failures_ms",
    "tests_per_sec",
    "unique_failure_signatures",
    "dynamic_unique_failure_signatures",
    "static_unique_failure_signatures",
    "fuzz_engine_overhead_ms",
    "fuzz_engine_overhead_fraction",
]


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Aggregate multiple analyze_scalability per_case_metrics.csv files."
    )
    parser.add_argument(
        "--input-glob",
        default="out/analysis/*/per_case_metrics.csv",
        help="Glob for per_case_metrics.csv files.",
    )
    parser.add_argument(
        "--out-dir",
        default="",
        help="Output directory. Default: out/analysis/aggregate_<unixms>",
    )
    parser.add_argument(
        "--no-plots",
        action="store_true",
        help="Skip PNG chart generation.",
    )
    return parser.parse_args()


def maybe_float(value: Any) -> float | None:
    if value is None:
        return None
    if isinstance(value, (int, float)):
        return float(value)
    text = str(value).strip()
    if text == "":
        return None
    try:
        return float(text)
    except Exception:
        return None


def suite_from_csv_path(path: Path) -> str:
    parent = path.parent.name
    if "_" not in parent:
        return parent
    return parent.rsplit("_", 1)[0]


def write_csv(path: Path, rows: list[dict[str, Any]], headers: list[str]) -> None:
    with path.open("w", encoding="utf-8", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=headers)
        writer.writeheader()
        for row in rows:
            writer.writerow(row)


def try_matplotlib():
    try:
        import matplotlib.pyplot as plt  # type: ignore
    except Exception:
        return None
    return plt


def render_errorbar_plots(
    out_dir: Path,
    aggregated: list[dict[str, Any]],
    no_plots: bool,
) -> list[str]:
    if no_plots:
        return []
    plt = try_matplotlib()
    if plt is None:
        return []

    plot_metrics = [
        ("time_to_all_unique_failures_ms", "Time to All Unique Failures (ms)"),
        ("duration_ms", "Duration (ms)"),
        ("tests_per_sec", "Tests per Second"),
        ("fuzz_engine_overhead_fraction", "Fuzz Engine Overhead Fraction"),
    ]

    by_suite: dict[str, list[dict[str, Any]]] = defaultdict(list)
    for row in aggregated:
        by_suite[row["suite"]].append(row)

    outputs: list[str] = []
    for metric, ylabel in plot_metrics:
        fig, ax = plt.subplots(figsize=(9, 5))
        for suite, rows in sorted(by_suite.items()):
            rows = sorted(rows, key=lambda r: int(r["bug_count"]))
            x = [int(r["bug_count"]) for r in rows]
            y = [float(r[f"{metric}_mean"]) for r in rows]
            yerr = [float(r[f"{metric}_std"]) for r in rows]
            ax.errorbar(x, y, yerr=yerr, marker="o", capsize=4, label=suite)
        ax.set_xlabel("Bug Count")
        ax.set_ylabel(ylabel)
        ax.set_title(f"{ylabel} vs Bug Count (mean ± std)")
        ax.grid(True, alpha=0.3)
        ax.legend()
        out = out_dir / f"{metric}_errorbar.png"
        fig.tight_layout()
        fig.savefig(out, dpi=160)
        plt.close(fig)
        outputs.append(str(out))
    return outputs


def main() -> int:
    args = parse_args()
    repo_root = Path.cwd()
    paths = sorted(Path(p).resolve() for p in glob.glob(str(repo_root / args.input_glob)))
    if not paths:
        raise FileNotFoundError(f"No files matched: {args.input_glob}")

    out_dir = (
        (repo_root / args.out_dir).resolve()
        if args.out_dir
        else repo_root / "out" / "analysis" / f"aggregate_{int(datetime.now().timestamp()*1000)}"
    )
    out_dir.mkdir(parents=True, exist_ok=True)

    raw_rows: list[dict[str, Any]] = []
    for path in paths:
        suite = suite_from_csv_path(path)
        run_id = path.parent.name
        with path.open("r", encoding="utf-8", newline="") as f:
            reader = csv.DictReader(f)
            for row in reader:
                row["suite"] = suite
                row["run_id"] = run_id
                row["source_csv"] = str(path)
                raw_rows.append(row)

    raw_csv = out_dir / "per_case_metrics_all_runs.csv"
    raw_headers = list(raw_rows[0].keys())
    write_csv(raw_csv, raw_rows, raw_headers)

    grouped: dict[tuple[str, str, str], list[dict[str, Any]]] = defaultdict(list)
    for row in raw_rows:
        grouped[(row["suite"], row["id"], row["bug_count"])].append(row)

    agg_rows: list[dict[str, Any]] = []
    for (suite, case_id, bug_count), rows in sorted(
        grouped.items(), key=lambda x: (x[0][0], int(x[0][2]), x[0][1])
    ):
        out: dict[str, Any] = {
            "suite": suite,
            "id": case_id,
            "bug_count": int(bug_count),
            "runs": len(rows),
        }
        for metric in NUMERIC_METRICS:
            vals = [
                maybe_float(r.get(metric))
                for r in rows
                if maybe_float(r.get(metric)) is not None
            ]
            if not vals:
                out[f"{metric}_mean"] = ""
                out[f"{metric}_std"] = ""
                out[f"{metric}_min"] = ""
                out[f"{metric}_max"] = ""
                continue
            out[f"{metric}_mean"] = statistics.mean(vals)
            out[f"{metric}_std"] = statistics.pstdev(vals) if len(vals) > 1 else 0.0
            out[f"{metric}_min"] = min(vals)
            out[f"{metric}_max"] = max(vals)
        agg_rows.append(out)

    agg_headers = ["suite", "id", "bug_count", "runs"]
    for metric in NUMERIC_METRICS:
        agg_headers.extend(
            [f"{metric}_mean", f"{metric}_std", f"{metric}_min", f"{metric}_max"]
        )
    agg_csv = out_dir / "per_case_metrics_agg.csv"
    write_csv(agg_csv, agg_rows, agg_headers)

    suite_summary_rows: list[dict[str, Any]] = []
    by_suite = defaultdict(list)
    for row in agg_rows:
        by_suite[row["suite"]].append(row)
    for suite, rows in sorted(by_suite.items()):
        bugs = sorted(int(r["bug_count"]) for r in rows)
        max_bug = max(bugs) if bugs else 0
        r_max = next((r for r in rows if int(r["bug_count"]) == max_bug), None)
        suite_summary_rows.append(
            {
                "suite": suite,
                "cases": len(rows),
                "max_bug_count": max_bug,
                "runs_per_case": rows[0]["runs"] if rows else 0,
                "duration_ms_mean_at_max_bug": (
                    r_max.get("duration_ms_mean", "") if r_max else ""
                ),
                "time_to_all_unique_failures_ms_mean_at_max_bug": (
                    r_max.get("time_to_all_unique_failures_ms_mean", "") if r_max else ""
                ),
                "tests_per_sec_mean_at_max_bug": (
                    r_max.get("tests_per_sec_mean", "") if r_max else ""
                ),
            }
        )
    suite_csv = out_dir / "suite_summary.csv"
    write_csv(
        suite_csv,
        suite_summary_rows,
        [
            "suite",
            "cases",
            "max_bug_count",
            "runs_per_case",
            "duration_ms_mean_at_max_bug",
            "time_to_all_unique_failures_ms_mean_at_max_bug",
            "tests_per_sec_mean_at_max_bug",
        ],
    )

    charts = render_errorbar_plots(out_dir, agg_rows, args.no_plots)

    report_lines = [
        "# Aggregated Scalability Report",
        "",
        f"- input_glob: `{args.input_glob}`",
        f"- run files: `{len(paths)}`",
        "",
        "## Outputs",
        "",
        f"- `{raw_csv}`",
        f"- `{agg_csv}`",
        f"- `{suite_csv}`",
    ]
    if charts:
        report_lines.extend(["", "## Charts", ""])
        for chart in charts:
            p = Path(chart)
            report_lines.append(f"### {p.name}")
            report_lines.append("")
            report_lines.append(f"![{p.name}]({p.name})")
            report_lines.append("")
    (out_dir / "report.md").write_text("\n".join(report_lines) + "\n", encoding="utf-8")

    print(f"aggregate_dir={out_dir}")
    print(f"raw_csv={raw_csv}")
    print(f"agg_csv={agg_csv}")
    print(f"suite_csv={suite_csv}")
    if charts:
        print("charts=" + ",".join(charts))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
