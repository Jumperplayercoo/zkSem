use anyhow::{anyhow, Context};
use rand::{rngs::StdRng, Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;
use tokio::process::Command;

use crate::adapters::circom;
use crate::cli;
use crate::inputgen::{gen, mutate, schema};
use crate::logging::{self, RunSummary, TestLogRow, TestOutcome, TimingMs, ToolVersions};
use crate::minimize::ddmin;
use crate::oracles::{constraint, metamorphic, signature};
use crate::paths;
use crate::transforms::text_transforms;

pub async fn run(args: cli::Args) -> anyhow::Result<()> {
    paths::ensure_out_dirs()?;
    match args.cmd {
        cli::Command::Fuzz {
            circuit,
            budget_sec,
            seed,
            metamorphic,
            metamorphic_scope,
            max_tests,
            timeout_ms,
            minimize,
            input,
        } => {
            let spec = FuzzSpec {
                case_id: None,
                circuit: PathBuf::from(circuit),
                schema_or_input: input.map(PathBuf::from),
                budget_sec,
                seed,
                max_tests,
                timeout_ms,
                metamorphic,
                metamorphic_scope,
                minimize,
            };
            run_fuzz_case(&spec).await?;
            Ok(())
        }
        cli::Command::Reproduce { dir } => run_reproduce(Path::new(&dir)).await,
        cli::Command::Validate {
            manifest,
            expected_dir,
            budget_sec,
            seed,
            max_tests,
            timeout_ms,
            metamorphic,
            metamorphic_scope,
            minimize,
            metamorphic_only,
        } => {
            let opts = ValidateOptions {
                manifest: PathBuf::from(manifest),
                expected_dir: PathBuf::from(expected_dir),
                budget_sec,
                seed,
                max_tests,
                timeout_ms,
                metamorphic,
                metamorphic_scope,
                minimize,
                metamorphic_only,
            };
            run_validate(&opts).await
        }
    }
}

#[derive(Debug, Clone)]
struct FuzzSpec {
    case_id: Option<String>,
    circuit: PathBuf,
    schema_or_input: Option<PathBuf>,
    budget_sec: u64,
    seed: u64,
    max_tests: u64,
    timeout_ms: u64,
    metamorphic: bool,
    metamorphic_scope: cli::MetamorphicScope,
    minimize: bool,
}

#[derive(Debug, Clone)]
struct FuzzRunReport {
    observed_tokens: BTreeSet<String>,
    summary_path: PathBuf,
}

#[derive(Debug, Clone)]
struct InputPlan {
    schema: schema::InputSchema,
    template: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
struct ValidateManifestRow {
    id: Option<String>,
    bug_id: Option<String>,
    name: Option<String>,
    category: Option<String>,
    source: Option<String>,
    circuit_path: Option<String>,
    path: Option<String>,
    schema_path: Option<String>,
    oracle_expected: Option<String>,
    expected_detection: Option<String>,
}

#[derive(Debug, Clone)]
struct ValidateOptions {
    manifest: PathBuf,
    expected_dir: PathBuf,
    budget_sec: u64,
    seed: u64,
    max_tests: u64,
    timeout_ms: u64,
    metamorphic: bool,
    metamorphic_scope: cli::MetamorphicScope,
    minimize: bool,
    metamorphic_only: bool,
}

#[derive(Debug, Clone, Serialize)]
struct ValidateCaseReport {
    id: String,
    circuit_path: String,
    source: String,
    category: String,
    oracle_expected: String,
    required_tokens: Vec<String>,
    optional_tokens: Vec<String>,
    observed_tokens: Vec<String>,
    missing_required_tokens: Vec<String>,
    unexpected_tokens: Vec<String>,
    passed: bool,
    summary_path: String,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct ValidateAggregateReport {
    timestamp: String,
    manifest_path: String,
    expected_dir: String,
    total_cases: usize,
    passed_cases: usize,
    failed_cases: usize,
    case_reports: Vec<ValidateCaseReport>,
}

#[derive(Debug, Clone, Default)]
struct ExpectedTokens {
    required: Vec<String>,
    optional: Vec<String>,
}

async fn run_fuzz_case(spec: &FuzzSpec) -> anyhow::Result<FuzzRunReport> {
    let circuit_path = std::fs::canonicalize(&spec.circuit)
        .with_context(|| format!("canonicalize circuit path {}", spec.circuit.display()))?;
    let circuit_src = std::fs::read_to_string(&circuit_path)
        .with_context(|| format!("read circuit {}", circuit_path.display()))?;
    let circuit_hash = hash_file(&circuit_path)?;
    let tool_versions = detect_tool_versions().await;
    let input_plan = build_input_plan(spec.schema_or_input.as_deref(), &circuit_src)?;
    let transforms = text_transforms::default_transforms();
    let pipeline_opts = circom::PipelineOptions {
        timeout_ms: spec.timeout_ms,
    };
    let log_path = paths::daily_log_path()?;
    let run_start = Instant::now();

    let mut observed_tokens = BTreeSet::new();
    let mut unique_signatures = HashSet::new();
    let mut reproducers = HashMap::<String, PathBuf>::new();
    let mut counters = OutcomeCounters::default();

    let mut static_ctx = StaticFindingsContext {
        circuit_path: &circuit_path,
        circuit_hash: &circuit_hash,
        seed: spec.seed,
        tool_versions: &tool_versions,
        log_path: &log_path,
        observed_tokens: &mut observed_tokens,
        unique_signatures: &mut unique_signatures,
        reproducers: &mut reproducers,
        counters: &mut counters,
    };
    append_static_findings(&circuit_src, &mut static_ctx)?;

    let mut previous_input: Option<Value> = input_plan.template.clone();
    for test_index in 0..spec.max_tests {
        if run_start.elapsed().as_secs() >= spec.budget_sec {
            break;
        }
        counters.tests_attempted += 1;

        let input_json = next_input(
            spec.seed,
            test_index,
            &input_plan.schema,
            input_plan.template.as_ref(),
            previous_input.as_ref(),
        );
        previous_input = Some(input_json.clone());

        let run_result = circom::run_circom_pipeline(
            &circuit_path,
            &circuit_hash,
            spec.seed,
            test_index,
            &input_json,
            pipeline_opts,
        )
        .await;
        let timing = timing_from_run(&run_result);
        let outcome = outcome_from_run(&run_result);
        let failure_signature = signature_from_outcome(&outcome, &circuit_hash);
        tally_outcome(&outcome, &mut counters, &mut observed_tokens);

        let mut reproducer_dir = None;
        if let Some(sig) = &failure_signature {
            if unique_signatures.insert(sig.clone()) {
                let dir = write_reproducer(sig, &circuit_path, &input_json, &outcome, None)?;
                reproducers.insert(sig.clone(), dir.clone());
                reproducer_dir = Some(dir.display().to_string());
                counters.reproducers_written += 1;
            } else if let Some(existing) = reproducers.get(sig) {
                reproducer_dir = Some(existing.display().to_string());
            }
        }

        if spec.minimize {
            if let Some(sig) = &failure_signature {
                if can_minimize(&outcome) {
                    let (minimized, stats) = minimize_failing_input(
                        &circuit_path,
                        &circuit_hash,
                        spec.seed,
                        test_index,
                        &input_json,
                        sig,
                        pipeline_opts,
                    )
                    .await?;
                    counters.minimization_rounds += stats.rounds as u64;
                    counters.minimization_candidates_tested += stats.candidates_tested as u64;
                    if let Some(min_input) = minimized {
                        counters.minimized_cases += 1;
                        if let Some(dir) = reproducers.get(sig) {
                            let path = dir.join("input.minimized.json");
                            std::fs::write(&path, serde_json::to_string_pretty(&min_input)?)
                                .with_context(|| format!("write {}", path.display()))?;
                        }
                    }
                }
            }
        }

        let row = TestLogRow {
            timestamp: logging::now_timestamp()?,
            circuit_path: circuit_path.display().to_string(),
            circuit_hash: circuit_hash.clone(),
            tool_versions: tool_versions.clone(),
            seed: spec.seed,
            test_index,
            input_json: input_json.clone(),
            timing_ms: timing,
            outcome: outcome.clone(),
            failure_signature: failure_signature.clone(),
            reproducer_dir: reproducer_dir.clone(),
        };
        logging::append_jsonl(&log_path, &row)?;

        if spec.metamorphic {
            let meta = metamorphic::run_metamorphic_oracle(metamorphic::MetamorphicRequest {
                circuit_path: &circuit_path,
                circuit_hash: &circuit_hash,
                input_json: &input_json,
                seed: spec.seed,
                test_index,
                base_run: &run_result,
                transforms: &transforms,
                opts: pipeline_opts,
                compare_scope: to_compare_scope(spec.metamorphic_scope),
            })
            .await?;
            if let Some(meta_res) = meta {
                let meta_outcome = TestOutcome::MetamorphicMismatch {
                    outputs_match: meta_res.outputs_match,
                    one_pass_one_fail: meta_res.one_pass_one_fail,
                    mismatch_kind: meta_res.mismatch_kind.clone(),
                    mismatch_signature: meta_res.mismatch_signature.clone(),
                    transform_sequence: meta_res.transform_sequence.clone(),
                };
                let meta_sig = signature_from_outcome(&meta_outcome, &circuit_hash);
                tally_outcome(&meta_outcome, &mut counters, &mut observed_tokens);

                let mut meta_reproducer = None;
                if let Some(sig) = &meta_sig {
                    if unique_signatures.insert(sig.clone()) {
                        let dir = write_reproducer(
                            sig,
                            &circuit_path,
                            &input_json,
                            &meta_outcome,
                            Some(&meta_res.transformed_circuit_path),
                        )?;
                        reproducers.insert(sig.clone(), dir.clone());
                        meta_reproducer = Some(dir.display().to_string());
                        counters.reproducers_written += 1;
                    } else if let Some(existing) = reproducers.get(sig) {
                        meta_reproducer = Some(existing.display().to_string());
                    }
                }

                let meta_row = TestLogRow {
                    timestamp: logging::now_timestamp()?,
                    circuit_path: circuit_path.display().to_string(),
                    circuit_hash: circuit_hash.clone(),
                    tool_versions: tool_versions.clone(),
                    seed: spec.seed,
                    test_index,
                    input_json: input_json.clone(),
                    timing_ms: TimingMs {
                        compile_ms: 0,
                        witness_ms: 0,
                        check_ms: 0,
                        total_ms: 0,
                    },
                    outcome: meta_outcome,
                    failure_signature: meta_sig,
                    reproducer_dir: meta_reproducer,
                };
                logging::append_jsonl(&log_path, &meta_row)?;
            }
        }
    }

    let summary = RunSummary {
        timestamp: logging::now_timestamp()?,
        circuit_path: circuit_path.display().to_string(),
        circuit_hash: circuit_hash.clone(),
        tool_versions: tool_versions.clone(),
        seed: spec.seed,
        budget_sec: spec.budget_sec,
        max_tests: spec.max_tests,
        metamorphic_enabled: spec.metamorphic,
        metamorphic_scope: metamorphic_scope_name(spec.metamorphic_scope).to_string(),
        minimization_enabled: spec.minimize,
        tests_attempted: counters.tests_attempted,
        static_findings: counters.static_findings,
        pass_count: counters.pass_count,
        timeout_count: counters.timeout_count,
        compile_fail_count: counters.compile_fail_count,
        witness_fail_count: counters.witness_fail_count,
        constraint_fail_count: counters.constraint_fail_count,
        metamorphic_mismatch_count: counters.metamorphic_mismatch_count,
        unique_failure_signatures: unique_signatures.len() as u64,
        reproducers_written: counters.reproducers_written,
        minimized_cases: counters.minimized_cases,
        minimization_rounds: counters.minimization_rounds,
        minimization_candidates_tested: counters.minimization_candidates_tested,
        duration_ms: run_start.elapsed().as_millis(),
        log_path: log_path.display().to_string(),
    };
    let summary_path = paths::logs_dir().join(format!(
        "summary_{}_{}_{}.json",
        short_hash(&circuit_hash),
        spec.seed,
        logging::unix_ms(),
    ));
    logging::write_summary_json(&summary_path, &summary)?;
    logging::append_summary_csv(&paths::logs_dir().join("fuzz_run_summaries.csv"), &summary)?;

    if let Some(id) = &spec.case_id {
        println!(
            "[validate] {}: attempted={} unique_failures={} summary={}",
            id,
            summary.tests_attempted,
            summary.unique_failure_signatures,
            summary_path.display()
        );
    } else {
        println!(
            "Fuzz complete: attempted={} unique_failures={} summary={}",
            summary.tests_attempted,
            summary.unique_failure_signatures,
            summary_path.display()
        );
    }

    Ok(FuzzRunReport {
        observed_tokens,
        summary_path,
    })
}

#[derive(Default)]
struct OutcomeCounters {
    tests_attempted: u64,
    static_findings: u64,
    pass_count: u64,
    timeout_count: u64,
    compile_fail_count: u64,
    witness_fail_count: u64,
    constraint_fail_count: u64,
    metamorphic_mismatch_count: u64,
    reproducers_written: u64,
    minimized_cases: u64,
    minimization_rounds: u64,
    minimization_candidates_tested: u64,
}

struct StaticFindingsContext<'a> {
    circuit_path: &'a Path,
    circuit_hash: &'a str,
    seed: u64,
    tool_versions: &'a ToolVersions,
    log_path: &'a Path,
    observed_tokens: &'a mut BTreeSet<String>,
    unique_signatures: &'a mut HashSet<String>,
    reproducers: &'a mut HashMap<String, PathBuf>,
    counters: &'a mut OutcomeCounters,
}

async fn run_reproduce(dir: &Path) -> anyhow::Result<()> {
    let dir = std::fs::canonicalize(dir)
        .with_context(|| format!("canonicalize reproducer dir {}", dir.display()))?;
    let circuit = dir.join("circuit.circom");
    let input = dir.join("input.json");
    if !circuit.exists() {
        return Err(anyhow!("missing {}", circuit.display()));
    }
    if !input.exists() {
        return Err(anyhow!("missing {}", input.display()));
    }

    let input_json: Value = serde_json::from_str(
        &std::fs::read_to_string(&input).with_context(|| format!("read {}", input.display()))?,
    )
    .with_context(|| format!("parse {}", input.display()))?;
    let circuit_hash = hash_file(&circuit)?;
    let run = circom::run_circom_pipeline(
        &circuit,
        &circuit_hash,
        0,
        0,
        &input_json,
        circom::PipelineOptions::default(),
    )
    .await;
    match run {
        Ok(ok) => {
            println!(
                "Reproducer succeeded: build_dir={} witness={}",
                ok.artifacts.build_dir.display(),
                ok.artifacts.witness_path.display()
            );
            Ok(())
        }
        Err(err) => Err(err).context("reproducer failed"),
    }
}

async fn run_validate(opts: &ValidateOptions) -> anyhow::Result<()> {
    if opts.metamorphic_only && !opts.metamorphic {
        return Err(anyhow!(
            "--metamorphic_only requires --metamorphic for validate runs"
        ));
    }

    let manifest_path = std::fs::canonicalize(&opts.manifest)
        .with_context(|| format!("canonicalize manifest {}", opts.manifest.display()))?;
    let mut rdr = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(&manifest_path)
        .with_context(|| format!("open manifest {}", manifest_path.display()))?;

    let mut case_reports = Vec::new();
    for row in rdr.deserialize::<ValidateManifestRow>() {
        let row = row.with_context(|| format!("parse row in {}", manifest_path.display()))?;
        let case_id = case_id_from_row(&row);
        let circuit_path = row
            .circuit_path
            .clone()
            .or(row.path.clone())
            .ok_or_else(|| anyhow!("manifest row `{}` missing circuit path", case_id))?;
        let mut token_spec = load_expected_tokens(&opts.expected_dir, &row, &case_id)?;
        if opts.metamorphic_only {
            token_spec.required = token_spec
                .required
                .into_iter()
                .filter(|tok| tok.starts_with("metamorphicmismatch"))
                .collect::<Vec<_>>();
            token_spec.optional = token_spec
                .optional
                .into_iter()
                .filter(|tok| tok.starts_with("metamorphicmismatch"))
                .collect::<Vec<_>>();
        }
        let required_tokens = token_spec.required.clone();
        let optional_tokens = token_spec.optional.clone();

        let spec = FuzzSpec {
            case_id: Some(case_id.clone()),
            circuit: PathBuf::from(&circuit_path),
            schema_or_input: row.schema_path.clone().map(PathBuf::from),
            budget_sec: opts.budget_sec,
            seed: opts.seed,
            max_tests: opts.max_tests,
            timeout_ms: opts.timeout_ms,
            metamorphic: opts.metamorphic,
            metamorphic_scope: opts.metamorphic_scope,
            minimize: opts.minimize,
        };

        let case_report = match run_fuzz_case(&spec).await {
            Ok(run_report) => {
                let observed = run_report
                    .observed_tokens
                    .into_iter()
                    .filter(|tok| !opts.metamorphic_only || tok.starts_with("metamorphicmismatch"))
                    .collect::<Vec<_>>();
                let missing_required_tokens = missing_tokens(&required_tokens, &observed);
                let unexpected_tokens =
                    unexpected_tokens(&required_tokens, &optional_tokens, &observed);
                let (passed, error) = if opts.metamorphic_only && required_tokens.is_empty() {
                    if unexpected_tokens.is_empty() {
                        (true, None)
                    } else {
                        (
                            false,
                            Some(format!(
                                "unexpected metamorphic findings: {}",
                                unexpected_tokens.join(",")
                            )),
                        )
                    }
                } else if missing_required_tokens.is_empty() {
                    (true, None)
                } else {
                    (
                        false,
                        Some(format!(
                            "missing required tokens: {}",
                            missing_required_tokens.join(",")
                        )),
                    )
                };
                ValidateCaseReport {
                    id: case_id,
                    circuit_path,
                    source: row.source.unwrap_or_default(),
                    category: row.category.unwrap_or_default(),
                    oracle_expected: row.oracle_expected.unwrap_or_default(),
                    required_tokens,
                    optional_tokens,
                    observed_tokens: observed,
                    missing_required_tokens,
                    unexpected_tokens,
                    passed,
                    summary_path: run_report.summary_path.display().to_string(),
                    error,
                }
            }
            Err(err) => ValidateCaseReport {
                id: case_id,
                circuit_path,
                source: row.source.unwrap_or_default(),
                category: row.category.unwrap_or_default(),
                oracle_expected: row.oracle_expected.unwrap_or_default(),
                required_tokens,
                optional_tokens,
                observed_tokens: Vec::new(),
                missing_required_tokens: Vec::new(),
                unexpected_tokens: Vec::new(),
                passed: false,
                summary_path: String::new(),
                error: Some(err.to_string()),
            },
        };
        println!(
            "[validate] {} => {}",
            case_report.id,
            if case_report.passed { "PASS" } else { "FAIL" }
        );
        case_reports.push(case_report);
    }

    let passed_cases = case_reports.iter().filter(|r| r.passed).count();
    let aggregate = ValidateAggregateReport {
        timestamp: logging::now_timestamp()?,
        manifest_path: manifest_path.display().to_string(),
        expected_dir: opts.expected_dir.display().to_string(),
        total_cases: case_reports.len(),
        passed_cases,
        failed_cases: case_reports.len().saturating_sub(passed_cases),
        case_reports: case_reports.clone(),
    };
    let ts = logging::unix_ms();
    let json_path = paths::validate_dir().join(format!("validate_{}.json", ts));
    let csv_path = paths::validate_dir().join(format!("validate_{}.csv", ts));
    std::fs::write(&json_path, serde_json::to_string_pretty(&aggregate)?)
        .with_context(|| format!("write {}", json_path.display()))?;
    write_validate_csv(&csv_path, &case_reports)?;

    println!(
        "Validation complete: {}/{} passed. json={} csv={}",
        aggregate.passed_cases,
        aggregate.total_cases,
        json_path.display(),
        csv_path.display()
    );

    if aggregate.failed_cases > 0 {
        return Err(anyhow!(
            "validation failed for {} case(s)",
            aggregate.failed_cases
        ));
    }
    Ok(())
}

fn write_validate_csv(path: &Path, reports: &[ValidateCaseReport]) -> anyhow::Result<()> {
    let mut wtr = csv::WriterBuilder::new()
        .has_headers(true)
        .from_path(path)
        .with_context(|| format!("open {}", path.display()))?;
    wtr.write_record([
        "id",
        "circuit_path",
        "passed",
        "required_tokens",
        "optional_tokens",
        "observed_tokens",
        "missing_required_tokens",
        "unexpected_tokens",
        "summary_path",
        "error",
    ])?;
    for report in reports {
        wtr.write_record([
            report.id.as_str(),
            report.circuit_path.as_str(),
            if report.passed { "true" } else { "false" },
            &report.required_tokens.join(";"),
            &report.optional_tokens.join(";"),
            &report.observed_tokens.join(";"),
            &report.missing_required_tokens.join(";"),
            &report.unexpected_tokens.join(";"),
            report.summary_path.as_str(),
            report.error.as_deref().unwrap_or(""),
        ])?;
    }
    wtr.flush()?;
    Ok(())
}

fn load_expected_tokens(
    expected_dir: &Path,
    row: &ValidateManifestRow,
    case_id: &str,
) -> anyhow::Result<ExpectedTokens> {
    let expected_file = expected_dir.join(format!("{}.json", case_id));
    let mut spec = ExpectedTokens::default();
    if expected_file.exists() {
        let raw = std::fs::read_to_string(&expected_file)
            .with_context(|| format!("read {}", expected_file.display()))?;
        let value: Value = serde_json::from_str(&raw)
            .with_context(|| format!("parse {}", expected_file.display()))?;
        let mut saw_any = false;
        if let Some(arr) = value.get("expected").and_then(|v| v.as_array()) {
            saw_any = true;
            for token in parse_token_array(arr) {
                spec.required.push(token);
            }
        }
        if let Some(arr) = value.get("optional").and_then(|v| v.as_array()) {
            saw_any = true;
            for token in parse_token_array(arr) {
                spec.optional.push(token);
            }
        }
        if let Some(arr) = value.as_array() {
            saw_any = true;
            for token in parse_token_array(arr) {
                spec.required.push(token);
            }
        }
        if saw_any {
            sort_dedup(&mut spec.required);
            sort_dedup(&mut spec.optional);
            return Ok(spec);
        }
    }

    if let Some(s) = &row.expected_detection {
        let tokens = s
            .split([',', ';'])
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .map(canonical_token)
            .collect::<Vec<_>>();
        if !tokens.is_empty() {
            spec.required = tokens;
            sort_dedup(&mut spec.required);
            return Ok(spec);
        }
    }

    if let Some(category) = &row.category {
        if !category.trim().is_empty() {
            spec.required = vec![canonical_token(&format!(
                "staticfinding:{}",
                category.trim()
            ))];
            return Ok(spec);
        }
    }

    Ok(spec)
}

fn expected_token_from_value(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Object(obj) => {
            let typ = obj.get("type").and_then(|x| x.as_str()).unwrap_or_default();
            let subtype = obj
                .get("subtype")
                .and_then(|x| x.as_str())
                .or_else(|| obj.get("category").and_then(|x| x.as_str()))
                .unwrap_or_default();
            if typ.is_empty() {
                None
            } else if subtype.is_empty() {
                Some(typ.to_string())
            } else {
                Some(format!("{}:{}", typ, subtype))
            }
        }
        _ => None,
    }
}

fn parse_token_array(arr: &[Value]) -> Vec<String> {
    arr.iter()
        .filter_map(expected_token_from_value)
        .map(|token| canonical_token(&token))
        .collect::<Vec<_>>()
}

fn observed_set(observed: &[String]) -> HashSet<String> {
    observed
        .iter()
        .map(|t| canonical_token(t))
        .collect::<HashSet<_>>()
}

fn missing_tokens(required: &[String], observed: &[String]) -> Vec<String> {
    if required.is_empty() {
        return Vec::new();
    }
    let observed = observed_set(observed);
    required
        .iter()
        .filter(|need| !observed.contains(&canonical_token(need)))
        .map(|s| canonical_token(s))
        .collect::<Vec<_>>()
}

fn unexpected_tokens(required: &[String], optional: &[String], observed: &[String]) -> Vec<String> {
    let allowed = required
        .iter()
        .chain(optional.iter())
        .map(|t| canonical_token(t))
        .collect::<HashSet<_>>();
    let mut out = observed
        .iter()
        .map(|t| canonical_token(t))
        .filter(|t| !allowed.contains(t))
        .collect::<Vec<_>>();
    sort_dedup(&mut out);
    out
}

fn sort_dedup(items: &mut Vec<String>) {
    items.sort();
    items.dedup();
}

fn case_id_from_row(row: &ValidateManifestRow) -> String {
    row.id
        .clone()
        .or_else(|| row.bug_id.clone())
        .or_else(|| row.name.clone())
        .unwrap_or_else(|| "case".to_string())
}

fn canonical_token(s: &str) -> String {
    s.trim().to_ascii_lowercase().replace(' ', "_")
}

fn append_static_findings(
    circuit_src: &str,
    ctx: &mut StaticFindingsContext<'_>,
) -> anyhow::Result<()> {
    for (idx, finding) in constraint::scan_circuit_for_findings(circuit_src)
        .into_iter()
        .enumerate()
    {
        ctx.counters.static_findings += 1;
        ctx.observed_tokens.insert(canonical_token(&format!(
            "StaticFinding:{}",
            finding.category
        )));
        let outcome = TestOutcome::StaticFinding {
            category: finding.category.clone(),
            message: finding.message.clone(),
            evidence: finding.evidence.clone(),
        };
        let signature = signature_from_outcome(&outcome, ctx.circuit_hash);
        let mut reproducer_dir = None;
        if let Some(sig) = &signature {
            if ctx.unique_signatures.insert(sig.clone()) {
                let dir = write_reproducer(
                    sig,
                    ctx.circuit_path,
                    &serde_json::json!({}),
                    &outcome,
                    None,
                )?;
                reproducer_dir = Some(dir.display().to_string());
                ctx.reproducers.insert(sig.clone(), dir);
                ctx.counters.reproducers_written += 1;
            } else if let Some(existing) = ctx.reproducers.get(sig) {
                reproducer_dir = Some(existing.display().to_string());
            }
        }
        let row = TestLogRow {
            timestamp: logging::now_timestamp()?,
            circuit_path: ctx.circuit_path.display().to_string(),
            circuit_hash: ctx.circuit_hash.to_string(),
            tool_versions: ctx.tool_versions.clone(),
            seed: ctx.seed,
            test_index: u64::MAX - idx as u64,
            input_json: serde_json::json!({}),
            timing_ms: TimingMs {
                compile_ms: 0,
                witness_ms: 0,
                check_ms: 0,
                total_ms: 0,
            },
            outcome,
            failure_signature: signature,
            reproducer_dir,
        };
        logging::append_jsonl(ctx.log_path, &row)?;
    }
    Ok(())
}

fn build_input_plan(path: Option<&Path>, circuit_src: &str) -> anyhow::Result<InputPlan> {
    if let Some(path) = path {
        if let Ok(schema) = schema::load_schema(path) {
            return Ok(InputPlan {
                schema,
                template: None,
            });
        }

        let raw =
            std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        let value: Value =
            serde_json::from_str(&raw).with_context(|| format!("parse {}", path.display()))?;
        if value.is_object() {
            let mut keys = value
                .as_object()
                .map(|m| m.keys().cloned().collect::<Vec<_>>())
                .unwrap_or_default();
            keys.sort();
            return Ok(InputPlan {
                schema: schema::schema_from_input_names(&keys),
                template: Some(value),
            });
        }
        return Err(anyhow!(
            "input file {} must be schema {{fields:[...]}} or JSON object template",
            path.display()
        ));
    }

    let names = parse_signal_input_names(circuit_src);
    if names.is_empty() {
        return Err(anyhow!(
            "failed to infer signal inputs from circuit; pass --input schema"
        ));
    }
    Ok(InputPlan {
        schema: schema::schema_from_input_names(&names),
        template: None,
    })
}

fn parse_signal_input_names(circuit_src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in circuit_src.lines() {
        let no_comment = line.split("//").next().unwrap_or_default().trim();
        if !no_comment.starts_with("signal input ") {
            continue;
        }
        let rest = no_comment.trim_start_matches("signal input ").trim();
        let token = rest
            .split([';', '[', ' ', '\t'])
            .find(|t| !t.is_empty())
            .unwrap_or_default();
        if !token.is_empty() {
            out.push(token.to_string());
        }
    }
    out.sort();
    out.dedup();
    out
}

fn next_input(
    seed: u64,
    test_index: u64,
    schema: &schema::InputSchema,
    template: Option<&Value>,
    previous: Option<&Value>,
) -> Value {
    if test_index == 0 {
        if let Some(t) = template {
            return mutate::mutate_input(seed, test_index, t);
        }
        return gen::gen_input(seed, test_index, schema);
    }

    let mut rng = StdRng::seed_from_u64(seed ^ test_index.rotate_left(19) ^ 0xA0761D6478BD642F);
    let roll = rng.gen_range(0..100);
    if roll < 45 {
        if let Some(prev) = previous {
            return mutate::mutate_input(seed, test_index, prev);
        }
    }
    if roll < 75 {
        if let Some(t) = template {
            return mutate::mutate_input(seed, test_index, t);
        }
    }
    gen::gen_input(seed, test_index, schema)
}

fn timing_from_run(run: &anyhow::Result<circom::CircomRunResult>) -> TimingMs {
    if let Ok(ok) = run {
        TimingMs {
            compile_ms: ok.compile_ms,
            witness_ms: ok.witness_ms,
            check_ms: ok.check_ms,
            total_ms: ok.compile_ms + ok.witness_ms + ok.check_ms,
        }
    } else {
        if let Err(err) = run {
            if let Some(detail) = err.downcast_ref::<circom::CircomRunFailure>() {
                return TimingMs {
                    compile_ms: detail.compile_ms,
                    witness_ms: detail.witness_ms,
                    check_ms: detail.check_ms,
                    total_ms: detail.compile_ms + detail.witness_ms + detail.check_ms,
                };
            }
        }
        TimingMs {
            compile_ms: 0,
            witness_ms: 0,
            check_ms: 0,
            total_ms: 0,
        }
    }
}

fn outcome_from_run(run: &anyhow::Result<circom::CircomRunResult>) -> TestOutcome {
    match run {
        Ok(_) => TestOutcome::Pass,
        Err(err) => {
            let msg = err.to_string();
            let lower = msg.to_ascii_lowercase();
            if lower.contains("timed out after") {
                let stage = if lower.contains("compile") {
                    "compile"
                } else if lower.contains("witness") {
                    "witness"
                } else if lower.contains("check") {
                    "check"
                } else {
                    "unknown"
                };
                return TestOutcome::Timeout {
                    stage: stage.to_string(),
                    message: msg,
                };
            }

            match constraint::classify_message(&msg) {
                constraint::ConstraintClass::CompileError => {
                    TestOutcome::CompileFail { message: msg }
                }
                constraint::ConstraintClass::WitnessError => {
                    TestOutcome::WitnessFail { message: msg }
                }
                constraint::ConstraintClass::AssertFailed
                | constraint::ConstraintClass::UnsatisfiedConstraint
                | constraint::ConstraintClass::Unknown => {
                    TestOutcome::ConstraintFail { message: msg }
                }
            }
        }
    }
}

fn signature_from_outcome(outcome: &TestOutcome, circuit_hash: &str) -> Option<String> {
    match outcome {
        TestOutcome::Pass => None,
        TestOutcome::Timeout { stage, message } => Some(signature::make_failure_signature(
            circuit_hash,
            "timeout",
            message,
            &[stage.clone()],
        )),
        TestOutcome::StaticFinding {
            category,
            message,
            evidence,
        } => Some(signature::make_failure_signature(
            circuit_hash,
            &format!("static:{}", category),
            message,
            evidence,
        )),
        TestOutcome::CompileFail { message } => Some(signature::make_failure_signature(
            circuit_hash,
            "compile",
            message,
            &[],
        )),
        TestOutcome::WitnessFail { message } => Some(signature::make_failure_signature(
            circuit_hash,
            "witness",
            message,
            &[],
        )),
        TestOutcome::ConstraintFail { message } => Some(signature::make_failure_signature(
            circuit_hash,
            "constraint",
            message,
            &[],
        )),
        TestOutcome::MetamorphicMismatch {
            mismatch_signature, ..
        } => Some(mismatch_signature.clone()),
    }
}

fn tally_outcome(
    outcome: &TestOutcome,
    counters: &mut OutcomeCounters,
    observed: &mut BTreeSet<String>,
) {
    match outcome {
        TestOutcome::Pass => {
            counters.pass_count += 1;
            observed.insert("pass".to_string());
        }
        TestOutcome::Timeout { stage, .. } => {
            counters.timeout_count += 1;
            observed.insert("timeout".to_string());
            observed.insert(format!("timeout:{}", stage));
        }
        TestOutcome::StaticFinding { category, .. } => {
            observed.insert(canonical_token(&format!("StaticFinding:{}", category)));
        }
        TestOutcome::CompileFail { .. } => {
            counters.compile_fail_count += 1;
            observed.insert("compilefail".to_string());
        }
        TestOutcome::WitnessFail { .. } => {
            counters.witness_fail_count += 1;
            observed.insert("witnessfail".to_string());
        }
        TestOutcome::ConstraintFail { .. } => {
            counters.constraint_fail_count += 1;
            observed.insert("constraintfail".to_string());
        }
        TestOutcome::MetamorphicMismatch { mismatch_kind, .. } => {
            counters.metamorphic_mismatch_count += 1;
            observed.insert("metamorphicmismatch".to_string());
            observed.insert(canonical_token(&format!(
                "metamorphicmismatch:{}",
                mismatch_kind
            )));
        }
    }
}

fn can_minimize(outcome: &TestOutcome) -> bool {
    matches!(
        outcome,
        TestOutcome::ConstraintFail { .. }
            | TestOutcome::WitnessFail { .. }
            | TestOutcome::Timeout { .. }
    )
}

async fn minimize_failing_input(
    circuit_path: &Path,
    circuit_hash: &str,
    seed: u64,
    test_index: u64,
    original_input: &Value,
    target_signature: &str,
    pipeline_opts: circom::PipelineOptions,
) -> anyhow::Result<(Option<Value>, ddmin::DdminStats)> {
    let mut current = original_input.clone();
    let mut stats = ddmin::DdminStats::default();
    let mut probe_index = 0u64;

    for _ in 0..16 {
        let candidates = ddmin::candidate_reductions(&current, 24);
        if candidates.is_empty() {
            break;
        }
        stats.rounds += 1;
        let mut accepted = None;

        for cand in candidates {
            stats.candidates_tested += 1;
            probe_index = probe_index.saturating_add(1);
            let run = circom::run_circom_pipeline(
                circuit_path,
                circuit_hash,
                seed,
                test_index
                    .saturating_add(1_000_000)
                    .saturating_add(probe_index),
                &cand,
                pipeline_opts,
            )
            .await;
            let outcome = outcome_from_run(&run);
            if let Some(sig) = signature_from_outcome(&outcome, circuit_hash) {
                if sig == target_signature {
                    accepted = Some(cand);
                    break;
                }
            }
        }

        if let Some(next) = accepted {
            stats.candidates_accepted += 1;
            if next == current {
                break;
            }
            current = next;
        } else {
            break;
        }
    }

    if &current != original_input {
        Ok((Some(current), stats))
    } else {
        Ok((None, stats))
    }
}

fn write_reproducer(
    signature_id: &str,
    circuit_path: &Path,
    input_json: &Value,
    outcome: &TestOutcome,
    transformed_variant: Option<&Path>,
) -> anyhow::Result<PathBuf> {
    let out_dir = paths::repro_dir().join(signature_id);
    paths::ensure_dir(&out_dir)?;

    let circuit_out = out_dir.join("circuit.circom");
    std::fs::copy(circuit_path, &circuit_out).with_context(|| {
        format!(
            "copy circuit {} -> {}",
            circuit_path.display(),
            circuit_out.display()
        )
    })?;

    if let Some(variant) = transformed_variant {
        let variant_out = out_dir.join("circuit_transformed.circom");
        std::fs::copy(variant, &variant_out).with_context(|| {
            format!(
                "copy transformed circuit {} -> {}",
                variant.display(),
                variant_out.display()
            )
        })?;
    }

    let input_out = out_dir.join("input.json");
    std::fs::write(&input_out, serde_json::to_string_pretty(input_json)?)
        .with_context(|| format!("write {}", input_out.display()))?;

    let readme = out_dir.join("README.txt");
    let summary = format!(
        "zkSem reproducer\n\nsignature: {}\noutcome: {}\n\nRun:\n  powershell -ExecutionPolicy Bypass -File .\\run.ps1\n",
        signature_id,
        outcome_label(outcome),
    );
    std::fs::write(&readme, summary).with_context(|| format!("write {}", readme.display()))?;

    let run_ps1 = out_dir.join("run.ps1");
    let ps1 = r#"$ErrorActionPreference = "Stop"

circom .\circuit.circom --r1cs --wasm --sym -o .
node .\circuit_js\generate_witness.js .\circuit_js\circuit.wasm .\input.json .\witness.wtns
snarkjs wtns check .\circuit.r1cs .\witness.wtns
"#;
    std::fs::write(&run_ps1, ps1).with_context(|| format!("write {}", run_ps1.display()))?;

    let run_sh = out_dir.join("run.sh");
    let sh = r#"#!/usr/bin/env bash
set -euo pipefail

circom ./circuit.circom --r1cs --wasm --sym -o .
node ./circuit_js/generate_witness.js ./circuit_js/circuit.wasm ./input.json ./witness.wtns
snarkjs wtns check ./circuit.r1cs ./witness.wtns
"#;
    std::fs::write(&run_sh, sh).with_context(|| format!("write {}", run_sh.display()))?;

    Ok(out_dir)
}

fn outcome_label(outcome: &TestOutcome) -> &'static str {
    match outcome {
        TestOutcome::Pass => "Pass",
        TestOutcome::Timeout { .. } => "Timeout",
        TestOutcome::StaticFinding { .. } => "StaticFinding",
        TestOutcome::CompileFail { .. } => "CompileFail",
        TestOutcome::WitnessFail { .. } => "WitnessFail",
        TestOutcome::ConstraintFail { .. } => "ConstraintFail",
        TestOutcome::MetamorphicMismatch { .. } => "MetamorphicMismatch",
    }
}

fn hash_file(path: &Path) -> anyhow::Result<String> {
    let data = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    let mut hasher = Sha256::new();
    hasher.update(&data);
    Ok(hex::encode(hasher.finalize()))
}

fn short_hash(hash: &str) -> &str {
    if hash.len() > 12 {
        &hash[..12]
    } else {
        hash
    }
}

async fn detect_tool_versions() -> ToolVersions {
    let circom = detect_version(&["circom", "--version"])
        .await
        .unwrap_or_else(|| "unknown".to_string());
    let node = detect_version(&["node", "-v"])
        .await
        .unwrap_or_else(|| "unknown".to_string());

    #[cfg(windows)]
    let snarkjs = detect_version(&["snarkjs.cmd", "--version"])
        .await
        .or_else(|| std_detect_version("snarkjs", "--version"))
        .unwrap_or_else(|| "unknown".to_string());

    #[cfg(not(windows))]
    let snarkjs = detect_version(&["snarkjs", "--version"])
        .await
        .unwrap_or_else(|| "unknown".to_string());

    ToolVersions {
        circom,
        snarkjs,
        node,
        zksem_commit: "unknown".to_string(),
    }
}

async fn detect_version(cmd: &[&str]) -> Option<String> {
    if cmd.is_empty() {
        return None;
    }
    let mut p = Command::new(cmd[0]);
    for arg in &cmd[1..] {
        p.arg(arg);
    }
    let out = p.output().await.ok()?;
    let txt = if !out.stdout.is_empty() {
        String::from_utf8_lossy(&out.stdout).to_string()
    } else {
        String::from_utf8_lossy(&out.stderr).to_string()
    };
    first_nonempty_line(&txt)
}

#[cfg(windows)]
fn std_detect_version(bin: &str, arg: &str) -> Option<String> {
    let out = std::process::Command::new(bin).arg(arg).output().ok()?;
    let txt = if !out.stdout.is_empty() {
        String::from_utf8_lossy(&out.stdout).to_string()
    } else {
        String::from_utf8_lossy(&out.stderr).to_string()
    };
    first_nonempty_line(&txt)
}

fn first_nonempty_line(s: &str) -> Option<String> {
    s.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(ToString::to_string)
}

fn to_compare_scope(scope: cli::MetamorphicScope) -> metamorphic::CompareScope {
    match scope {
        cli::MetamorphicScope::PassFail => metamorphic::CompareScope::PassFail,
        cli::MetamorphicScope::PublicIo => metamorphic::CompareScope::PublicIo,
        cli::MetamorphicScope::FullWitness => metamorphic::CompareScope::FullWitness,
    }
}

fn metamorphic_scope_name(scope: cli::MetamorphicScope) -> &'static str {
    match scope {
        cli::MetamorphicScope::PassFail => "pass_fail",
        cli::MetamorphicScope::PublicIo => "public_io",
        cli::MetamorphicScope::FullWitness => "full_witness",
    }
}

#[cfg(test)]
mod tests {
    use super::{missing_tokens, unexpected_tokens};

    #[test]
    fn missing_tokens_reports_unmet_requirements() {
        let required = vec![
            "staticfinding:assigned_not_constrained".to_string(),
            "constraintfail".to_string(),
        ];
        let observed = vec!["constraintfail".to_string()];
        let missing = missing_tokens(&required, &observed);
        assert_eq!(missing, vec!["staticfinding:assigned_not_constrained"]);
    }

    #[test]
    fn unexpected_tokens_ignores_optional_tokens() {
        let required = vec!["staticfinding:unused_public_input".to_string()];
        let optional = vec!["metamorphicmismatch".to_string()];
        let observed = vec![
            "staticfinding:unused_public_input".to_string(),
            "metamorphicmismatch".to_string(),
            "constraintfail".to_string(),
        ];
        let extra = unexpected_tokens(&required, &optional, &observed);
        assert_eq!(extra, vec!["constraintfail"]);
    }
}
