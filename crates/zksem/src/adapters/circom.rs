use anyhow::{anyhow, Context};
use serde_json::Value;
use std::fmt::{Display, Formatter};
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::time::Instant;
use tokio::process::Command;
use tokio::time::timeout;

use crate::paths;

/// Result of running an external command.
#[derive(Debug, Clone)]
pub struct CmdOutput {
    pub status_code: i32,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Clone, Copy)]
pub struct PipelineOptions {
    pub timeout_ms: u64,
}

impl Default for PipelineOptions {
    fn default() -> Self {
        Self { timeout_ms: 30_000 }
    }
}

async fn run_cmd(mut cmd: Command, stage_name: &str, timeout_ms: u64) -> anyhow::Result<CmdOutput> {
    let fut = cmd.output();
    let output = timeout(Duration::from_millis(timeout_ms), fut)
        .await
        .map_err(|_| anyhow!("{} timed out after {}ms", stage_name, timeout_ms))?
        .context("failed to spawn process")?;
    let status_code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    Ok(CmdOutput {
        status_code,
        stdout,
        stderr,
    })
}

fn merged_output(out: &CmdOutput) -> String {
    match (out.stderr.trim().is_empty(), out.stdout.trim().is_empty()) {
        (false, false) => format!("{}\n{}", out.stderr.trim(), out.stdout.trim()),
        (false, true) => out.stderr.trim().to_string(),
        (true, false) => out.stdout.trim().to_string(),
        (true, true) => String::new(),
    }
}

/// Build artifacts for a single test.
/// build_dir is the per-test directory.
#[derive(Debug, Clone)]
pub struct CircomArtifacts {
    pub build_dir: PathBuf,
    pub r1cs_path: PathBuf,
    pub witness_path: PathBuf,
}

/// Derive a safe "stem" from a circuit path: foo/bar/baz.circom -> baz
fn circuit_stem(circuit_path: &Path) -> anyhow::Result<String> {
    let stem = circuit_path
        .file_stem()
        .ok_or_else(|| anyhow!("circuit path missing file_stem: {}", circuit_path.display()))?
        .to_string_lossy()
        .to_string();

    if stem.is_empty() {
        return Err(anyhow!("empty circuit stem for {}", circuit_path.display()));
    }
    Ok(stem)
}

/// Compile a circuit into a given build directory.
/// Generates: <stem>.r1cs, <stem>.sym, <stem>_js/<stem>.wasm, generate_witness.js, etc.
pub async fn compile_circom(
    circuit_path: &Path,
    build_dir: &Path,
    opts: PipelineOptions,
) -> anyhow::Result<CmdOutput> {
    paths::ensure_dir(build_dir)?;

    // Use absolute path to avoid cwd weirdness.
    let circuit_abs = std::fs::canonicalize(circuit_path)
        .with_context(|| format!("canonicalize circuit path: {}", circuit_path.display()))?;

    // circom <circuit> --r1cs --wasm --sym -o <build_dir>
    let mut cmd = Command::new("circom");
    cmd.arg(circuit_abs)
        .arg("--r1cs")
        .arg("--wasm")
        .arg("--sym")
        .arg("-o")
        .arg(build_dir);

    let out = run_cmd(cmd, "compile", opts.timeout_ms).await?;

    if out.status_code != 0 {
        return Err(anyhow!(
            "circom compile failed (code={}):\n{}",
            out.status_code,
            merged_output(&out)
        ));
    }

    Ok(out)
}

/// Write input.json and run generate_witness.js.
/// Returns witness path on success.
pub async fn generate_witness(
    build_dir: &Path,
    circuit_stem: &str,
    input: &Value,
    opts: PipelineOptions,
) -> anyhow::Result<(PathBuf, CmdOutput)> {
    // Write input.json in build_dir
    let input_path = build_dir.join("input.json");
    let input_str = serde_json::to_string_pretty(input)?;
    std::fs::write(&input_path, input_str)
        .with_context(|| format!("write input.json to {}", input_path.display()))?;

    let js_dir = build_dir.join(format!("{}_js", circuit_stem));
    let gen_witness_js = js_dir.join("generate_witness.js");
    let wasm_path = js_dir.join(format!("{}.wasm", circuit_stem));
    let witness_path = build_dir.join("witness.wtns");

    // Validate expected files exist
    if !gen_witness_js.exists() {
        return Err(anyhow!(
            "missing generate_witness.js at {}",
            gen_witness_js.display()
        ));
    }
    if !wasm_path.exists() {
        return Err(anyhow!("missing wasm at {}", wasm_path.display()));
    }

    // node <.../generate_witness.js> <.../circuit.wasm> input.json witness.wtns
    let mut cmd = Command::new("node");
    cmd.arg(gen_witness_js)
        .arg(wasm_path)
        .arg(&input_path)
        .arg(&witness_path);

    let out = run_cmd(cmd, "witness", opts.timeout_ms).await?;
    if out.status_code != 0 {
        return Err(anyhow!(
            "witness generation failed (code={}):\n{}",
            out.status_code,
            merged_output(&out)
        ));
    }

    if !witness_path.exists() {
        return Err(anyhow!(
            "witness generation reported success but witness missing at {}",
            witness_path.display()
        ));
    }

    Ok((witness_path, out))
}

/// Run snarkjs witness check: snarkjs wtns check <r1cs> <witness>
pub async fn check_witness(
    r1cs_path: &Path,
    witness_path: &Path,
    opts: PipelineOptions,
) -> anyhow::Result<CmdOutput> {
    if !r1cs_path.exists() {
        return Err(anyhow!("missing r1cs at {}", r1cs_path.display()));
    }
    if !witness_path.exists() {
        return Err(anyhow!("missing witness at {}", witness_path.display()));
    }

    #[cfg(windows)]
    let mut cmd = Command::new("snarkjs.cmd");
    #[cfg(not(windows))]
    let mut cmd = Command::new("snarkjs");
    cmd.arg("wtns")
        .arg("check")
        .arg(r1cs_path)
        .arg(witness_path);

    let out = run_cmd(cmd, "check", opts.timeout_ms).await?;
    if out.status_code != 0 {
        return Err(anyhow!(
            "snarkjs wtns check failed (code={}):\n{}",
            out.status_code,
            merged_output(&out)
        ));
    }
    Ok(out)
}

/// Export witness to JSON using snarkjs:
/// snarkjs wtns export json <witness.wtns> <out.json>
pub async fn export_witness_json(
    witness_path: &Path,
    output_json_path: &Path,
    opts: PipelineOptions,
) -> anyhow::Result<Value> {
    if !witness_path.exists() {
        return Err(anyhow!("missing witness at {}", witness_path.display()));
    }
    if let Some(parent) = output_json_path.parent() {
        paths::ensure_dir(parent)?;
    }

    #[cfg(windows)]
    let mut cmd = Command::new("snarkjs.cmd");
    #[cfg(not(windows))]
    let mut cmd = Command::new("snarkjs");
    cmd.arg("wtns")
        .arg("export")
        .arg("json")
        .arg(witness_path)
        .arg(output_json_path);

    let out = run_cmd(cmd, "witness_export", opts.timeout_ms).await?;
    if out.status_code != 0 {
        return Err(anyhow!(
            "snarkjs wtns export json failed (code={}):\n{}",
            out.status_code,
            merged_output(&out)
        ));
    }
    if !output_json_path.exists() {
        return Err(anyhow!(
            "witness export reported success but output missing at {}",
            output_json_path.display()
        ));
    }

    let raw = std::fs::read_to_string(output_json_path)
        .with_context(|| format!("read witness json {}", output_json_path.display()))?;
    let value: Value = serde_json::from_str(&raw)
        .with_context(|| format!("parse witness json {}", output_json_path.display()))?;
    Ok(value)
}

pub async fn public_witness_prefix_len(
    r1cs_path: &Path,
    opts: PipelineOptions,
) -> anyhow::Result<usize> {
    if !r1cs_path.exists() {
        return Err(anyhow!("missing r1cs at {}", r1cs_path.display()));
    }

    #[cfg(windows)]
    let mut cmd = Command::new("snarkjs.cmd");
    #[cfg(not(windows))]
    let mut cmd = Command::new("snarkjs");
    cmd.arg("r1cs").arg("info").arg(r1cs_path);

    let out = run_cmd(cmd, "r1cs_info", opts.timeout_ms).await?;
    if out.status_code != 0 {
        return Err(anyhow!(
            "snarkjs r1cs info failed (code={}):\n{}",
            out.status_code,
            merged_output(&out)
        ));
    }

    let merged = merged_output(&out);
    let n_public_inputs = parse_r1cs_metric(&merged, "nPublicInputs")
        .or_else(|| parse_r1cs_metric(&merged, "nPubInputs"))
        .or_else(|| parse_r1cs_metric_by_phrase(&merged, "public inputs"))
        .ok_or_else(|| anyhow!("failed to parse nPublicInputs from r1cs info"))?;
    let n_outputs = parse_r1cs_metric(&merged, "nOutputs")
        .or_else(|| parse_r1cs_metric_by_phrase(&merged, "outputs"))
        .ok_or_else(|| anyhow!("failed to parse nOutputs from r1cs info"))?;

    Ok(1usize
        .saturating_add(n_public_inputs)
        .saturating_add(n_outputs))
}

fn parse_r1cs_metric(s: &str, key: &str) -> Option<usize> {
    for line in s.lines() {
        if !line.contains(key) {
            continue;
        }
        if let Some((_, rhs)) = line.split_once(':') {
            let digits = rhs
                .chars()
                .skip_while(|c| !c.is_ascii_digit())
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>();
            if let Ok(v) = digits.parse::<usize>() {
                return Some(v);
            }
        }
    }
    None
}

fn parse_r1cs_metric_by_phrase(s: &str, phrase: &str) -> Option<usize> {
    let phrase = phrase.to_ascii_lowercase();
    for line in s.lines() {
        let lower = line.to_ascii_lowercase();
        if !lower.contains(&phrase) {
            continue;
        }
        if let Some(v) = parse_first_usize(line) {
            return Some(v);
        }
    }
    None
}

fn parse_first_usize(s: &str) -> Option<usize> {
    let digits = s
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>();
    digits.parse::<usize>().ok()
}

#[cfg(test)]
mod tests {
    use super::{parse_r1cs_metric, parse_r1cs_metric_by_phrase};

    #[test]
    fn parse_r1cs_metric_reads_values() {
        let sample = r#"
        [INFO]  snarkJS: Curve: bn-128
        [INFO]  snarkJS: # of Wires: 8
        [INFO]  snarkJS: # of Constraints: 7
        [INFO]  snarkJS: nPublicInputs: 2
        [INFO]  snarkJS: nOutputs: 1
        "#;
        assert_eq!(parse_r1cs_metric(sample, "nPublicInputs"), Some(2));
        assert_eq!(parse_r1cs_metric(sample, "nOutputs"), Some(1));
        assert_eq!(parse_r1cs_metric(sample, "missing"), None);
    }

    #[test]
    fn parse_r1cs_metric_phrase_reads_variants() {
        let sample = r#"
        [INFO]  snarkJS: # of Public Inputs: 4
        [INFO]  snarkJS: # of Outputs: 2
        "#;
        assert_eq!(
            parse_r1cs_metric_by_phrase(sample, "public inputs"),
            Some(4)
        );
        assert_eq!(parse_r1cs_metric_by_phrase(sample, "outputs"), Some(2));
    }
}

/// Execute compile, witness generation, and witness check for one test case.
#[derive(Debug, Clone)]
pub struct CircomRunResult {
    pub artifacts: CircomArtifacts,
    pub compile_ms: u128,
    pub witness_ms: u128,
    pub check_ms: u128,
}

#[derive(Debug, Clone)]
pub struct CircomRunFailure {
    pub compile_ms: u128,
    pub witness_ms: u128,
    pub check_ms: u128,
    pub message: String,
}

impl Display for CircomRunFailure {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for CircomRunFailure {}

pub async fn run_circom_pipeline(
    circuit_path: &Path,
    circuit_hash: &str,
    seed: u64,
    test_index: u64,
    input: &Value,
    opts: PipelineOptions,
) -> anyhow::Result<CircomRunResult> {
    let stem = circuit_stem(circuit_path)?;
    let build_dir = paths::test_work_dir(circuit_hash, seed, test_index);
    paths::ensure_dir(&build_dir)?;

    // Compile
    let t0 = Instant::now();
    let compile_result = compile_circom(circuit_path, &build_dir, opts).await;
    let compile_ms = t0.elapsed().as_millis();
    if let Err(err) = compile_result {
        return Err(CircomRunFailure {
            compile_ms,
            witness_ms: 0,
            check_ms: 0,
            message: err.to_string(),
        }
        .into());
    }

    // Expected R1CS file produced by circom is typically: <build_dir>/<stem>.r1cs
    let r1cs_path = build_dir.join(format!("{}.r1cs", &stem));
    if !r1cs_path.exists() {
        return Err(anyhow!(
            "compile succeeded but r1cs missing at {}",
            r1cs_path.display()
        ));
    }

    // Witness
    let t1 = Instant::now();
    let witness_result = generate_witness(&build_dir, &stem, input, opts).await;
    let witness_ms = t1.elapsed().as_millis();
    let witness_path = match witness_result {
        Ok((witness_path, _witness_out)) => witness_path,
        Err(err) => {
            return Err(CircomRunFailure {
                compile_ms,
                witness_ms,
                check_ms: 0,
                message: err.to_string(),
            }
            .into());
        }
    };

    // Check
    let t2 = Instant::now();
    let check_result = check_witness(&r1cs_path, &witness_path, opts).await;
    let check_ms = t2.elapsed().as_millis();
    if let Err(err) = check_result {
        return Err(CircomRunFailure {
            compile_ms,
            witness_ms,
            check_ms,
            message: err.to_string(),
        }
        .into());
    }

    Ok(CircomRunResult {
        artifacts: CircomArtifacts {
            build_dir,
            r1cs_path,
            witness_path,
        },
        compile_ms,
        witness_ms,
        check_ms,
    })
}
