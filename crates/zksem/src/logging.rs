use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::{fs::OpenOptions, io::Write, path::Path};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolVersions {
    pub circom: String,
    pub snarkjs: String,
    pub node: String,
    pub zksem_commit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimingMs {
    pub compile_ms: u128,
    pub witness_ms: u128,
    pub check_ms: u128,
    pub total_ms: u128,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TestOutcome {
    Pass,
    Timeout {
        stage: String,
        message: String,
    },
    StaticFinding {
        category: String,
        message: String,
        evidence: Vec<String>,
    },
    ConstraintFail {
        message: String,
    },
    CompileFail {
        message: String,
    },
    WitnessFail {
        message: String,
    },
    MetamorphicMismatch {
        outputs_match: bool,
        one_pass_one_fail: bool,
        mismatch_kind: String,
        mismatch_signature: String,
        transform_sequence: Vec<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestLogRow {
    pub timestamp: String,
    pub circuit_path: String,
    pub circuit_hash: String,
    pub tool_versions: ToolVersions,
    pub seed: u64,
    pub test_index: u64,
    pub input_json: serde_json::Value,
    pub timing_ms: TimingMs,
    pub outcome: TestOutcome,
    pub failure_signature: Option<String>,
    pub reproducer_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunSummary {
    pub timestamp: String,
    pub circuit_path: String,
    pub circuit_hash: String,
    pub tool_versions: ToolVersions,
    pub seed: u64,
    pub budget_sec: u64,
    pub max_tests: u64,
    pub metamorphic_enabled: bool,
    pub metamorphic_scope: String,
    pub minimization_enabled: bool,
    pub tests_attempted: u64,
    pub static_findings: u64,
    pub pass_count: u64,
    pub timeout_count: u64,
    pub compile_fail_count: u64,
    pub witness_fail_count: u64,
    pub constraint_fail_count: u64,
    pub metamorphic_mismatch_count: u64,
    pub unique_failure_signatures: u64,
    pub reproducers_written: u64,
    pub minimized_cases: u64,
    pub minimization_rounds: u64,
    pub minimization_candidates_tested: u64,
    pub duration_ms: u128,
    pub log_path: String,
}

pub fn now_timestamp() -> anyhow::Result<String> {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .context("format RFC3339 timestamp")
}

pub fn unix_ms() -> i128 {
    OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000
}

pub fn append_jsonl(path: &Path, row: &TestLogRow) -> anyhow::Result<()> {
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("open log file {}", path.display()))?;
    let line = serde_json::to_string(row).context("serialize log row to json")?;
    writeln!(f, "{}", line).context("write jsonl line")?;
    Ok(())
}

pub fn write_summary_json(path: &Path, summary: &RunSummary) -> anyhow::Result<()> {
    let s = serde_json::to_string_pretty(summary).context("serialize summary json")?;
    std::fs::write(path, s).with_context(|| format!("write summary json {}", path.display()))?;
    Ok(())
}

pub fn append_summary_csv(path: &Path, summary: &RunSummary) -> anyhow::Result<()> {
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("open summary csv {}", path.display()))?;

    let file_len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let mut include_scope_col = true;
    if file_len == 0 {
        writeln!(
            f,
            "timestamp,circuit_path,circuit_hash,circom_version,snarkjs_version,node_version,zksem_commit,seed,budget_sec,max_tests,metamorphic_enabled,metamorphic_scope,minimization_enabled,tests_attempted,static_findings,pass_count,timeout_count,compile_fail_count,witness_fail_count,constraint_fail_count,metamorphic_mismatch_count,unique_failure_signatures,reproducers_written,minimized_cases,minimization_rounds,minimization_candidates_tested,duration_ms,log_path"
        )
        .context("write summary csv header")?;
    } else {
        let first_line = std::fs::read_to_string(path)
            .ok()
            .and_then(|s| s.lines().next().map(ToString::to_string))
            .unwrap_or_default();
        include_scope_col = first_line.contains("metamorphic_scope");
    }

    if include_scope_col {
        writeln!(
            f,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            csv_escape(&summary.timestamp),
            csv_escape(&summary.circuit_path),
            csv_escape(&summary.circuit_hash),
            csv_escape(&summary.tool_versions.circom),
            csv_escape(&summary.tool_versions.snarkjs),
            csv_escape(&summary.tool_versions.node),
            csv_escape(&summary.tool_versions.zksem_commit),
            summary.seed,
            summary.budget_sec,
            summary.max_tests,
            summary.metamorphic_enabled,
            csv_escape(&summary.metamorphic_scope),
            summary.minimization_enabled,
            summary.tests_attempted,
            summary.static_findings,
            summary.pass_count,
            summary.timeout_count,
            summary.compile_fail_count,
            summary.witness_fail_count,
            summary.constraint_fail_count,
            summary.metamorphic_mismatch_count,
            summary.unique_failure_signatures,
            summary.reproducers_written,
            summary.minimized_cases,
            summary.minimization_rounds,
            summary.minimization_candidates_tested,
            summary.duration_ms,
            csv_escape(&summary.log_path)
        )
        .context("write summary csv row")?;
    } else {
        writeln!(
            f,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            csv_escape(&summary.timestamp),
            csv_escape(&summary.circuit_path),
            csv_escape(&summary.circuit_hash),
            csv_escape(&summary.tool_versions.circom),
            csv_escape(&summary.tool_versions.snarkjs),
            csv_escape(&summary.tool_versions.node),
            csv_escape(&summary.tool_versions.zksem_commit),
            summary.seed,
            summary.budget_sec,
            summary.max_tests,
            summary.metamorphic_enabled,
            summary.minimization_enabled,
            summary.tests_attempted,
            summary.static_findings,
            summary.pass_count,
            summary.timeout_count,
            summary.compile_fail_count,
            summary.witness_fail_count,
            summary.constraint_fail_count,
            summary.metamorphic_mismatch_count,
            summary.unique_failure_signatures,
            summary.reproducers_written,
            summary.minimized_cases,
            summary.minimization_rounds,
            summary.minimization_candidates_tested,
            summary.duration_ms,
            csv_escape(&summary.log_path)
        )
        .context("write summary csv row legacy")?;
    }
    Ok(())
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}
