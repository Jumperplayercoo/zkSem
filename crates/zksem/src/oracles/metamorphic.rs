use anyhow::Context;
use serde_json::Value;
use std::path::{Path, PathBuf};

use crate::adapters::circom;
use crate::oracles::signature;
use crate::transforms::text_transforms::{self, Transform};

#[derive(Debug, Clone)]
pub struct MetamorphicResult {
    pub outputs_match: bool,
    pub one_pass_one_fail: bool,
    pub mismatch_kind: String,
    pub mismatch_signature: String,
    pub transform_sequence: Vec<String>,
    pub transformed_circuit_path: PathBuf,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum CompareScope {
    PassFail,
    PublicIo,
    FullWitness,
}

pub struct MetamorphicRequest<'a> {
    pub circuit_path: &'a Path,
    pub circuit_hash: &'a str,
    pub input_json: &'a Value,
    pub seed: u64,
    pub test_index: u64,
    pub base_run: &'a anyhow::Result<circom::CircomRunResult>,
    pub transforms: &'a [Box<dyn Transform + Send + Sync>],
    pub opts: circom::PipelineOptions,
    pub compare_scope: CompareScope,
}

pub async fn run_metamorphic_oracle(
    req: MetamorphicRequest<'_>,
) -> anyhow::Result<Option<MetamorphicResult>> {
    if req.base_run.is_err() {
        return Ok(None);
    }

    let src = std::fs::read_to_string(req.circuit_path)
        .with_context(|| format!("read circuit {}", req.circuit_path.display()))?;

    let (transformed_src, transform_sequence) =
        text_transforms::apply_transform_sequence(&src, req.seed, req.test_index, req.transforms)?;
    if transform_sequence.is_empty() || transformed_src == src {
        return Ok(None);
    }

    let variant_path = write_transformed_variant(
        req.circuit_path,
        req.circuit_hash,
        req.seed,
        req.test_index,
        &transformed_src,
    )?;
    let transformed_hash = format!("{}_meta", req.circuit_hash);
    let transformed_run = circom::run_circom_pipeline(
        &variant_path,
        &transformed_hash,
        req.seed,
        req.test_index,
        req.input_json,
        req.opts,
    )
    .await;

    if let Err(err) = &transformed_run {
        let msg = err.to_string().to_ascii_lowercase();
        if msg.contains("circom compile failed")
            || msg.contains("parse error")
            || msg.contains("non quadratic")
            || msg.contains("error[t")
        {
            return Ok(None);
        }
    }

    let base_pass = req.base_run.is_ok();
    let transformed_pass = transformed_run.is_ok();
    let one_pass_one_fail = base_pass != transformed_pass;

    let mut outputs_match = false;
    let (mismatch_kind, mismatch_detail) = if base_pass && transformed_pass {
        if req.compare_scope == CompareScope::PassFail {
            return Ok(None);
        }

        let base = match req.base_run.as_ref() {
            Ok(v) => v,
            Err(_) => return Ok(None),
        };
        let transformed = match transformed_run.as_ref() {
            Ok(v) => v,
            Err(_) => return Ok(None),
        };

        let base_witness_json = match circom::export_witness_json(
            &base.artifacts.witness_path,
            &base.artifacts.build_dir.join("witness.export.json"),
            req.opts,
        )
        .await
        {
            Ok(v) => v,
            Err(_) => return Ok(None),
        };
        let transformed_witness_json = match circom::export_witness_json(
            &transformed.artifacts.witness_path,
            &transformed.artifacts.build_dir.join("witness.export.json"),
            req.opts,
        )
        .await
        {
            Ok(v) => v,
            Err(_) => return Ok(None),
        };

        let base_values = match flatten_witness_values(&base_witness_json) {
            Ok(v) => v,
            Err(_) => return Ok(None),
        };
        let transformed_values = match flatten_witness_values(&transformed_witness_json) {
            Ok(v) => v,
            Err(_) => return Ok(None),
        };
        if req.compare_scope == CompareScope::PublicIo {
            let base_prefix = match circom::public_witness_prefix_len(
                &base.artifacts.r1cs_path,
                req.opts,
            )
            .await
            {
                Ok(v) => v,
                Err(_) => return Ok(None),
            };
            let transformed_prefix =
                match circom::public_witness_prefix_len(&transformed.artifacts.r1cs_path, req.opts)
                    .await
                {
                    Ok(v) => v,
                    Err(_) => return Ok(None),
                };

            if base_prefix != transformed_prefix {
                return Ok(Some(MetamorphicResult {
                    outputs_match: false,
                    one_pass_one_fail,
                    mismatch_kind: "public_io_shape_mismatch".to_string(),
                    mismatch_signature: signature::make_failure_signature(
                        req.circuit_hash,
                        "metamorphic",
                        &format!(
                            "public_io prefix mismatch: base_prefix={} transformed_prefix={}",
                            base_prefix, transformed_prefix
                        ),
                        &transform_sequence,
                    ),
                    transform_sequence,
                    transformed_circuit_path: variant_path,
                }));
            }

            let prefix = base_prefix;
            if prefix == 0 || base_values.len() < prefix || transformed_values.len() < prefix {
                return Ok(None);
            }
            outputs_match = base_values[..prefix] == transformed_values[..prefix];
            if outputs_match {
                return Ok(None);
            }
            (
                "public_io_mismatch".to_string(),
                Some(first_witness_mismatch_message(
                    &base_values[..prefix],
                    &transformed_values[..prefix],
                )),
            )
        } else {
            outputs_match = base_values == transformed_values;
            if outputs_match {
                return Ok(None);
            }
            (
                "witness_mismatch".to_string(),
                Some(first_witness_mismatch_message(
                    &base_values,
                    &transformed_values,
                )),
            )
        }
    } else if one_pass_one_fail {
        let base_msg = result_message(req.base_run);
        let trans_msg = result_message(&transformed_run);
        (
            "pass_fail_divergence".to_string(),
            Some(format!("base={} transformed={}", base_msg, trans_msg)),
        )
    } else {
        return Ok(None);
    };

    let mismatch_signature = signature::make_failure_signature(
        req.circuit_hash,
        "metamorphic",
        mismatch_detail.as_deref().unwrap_or("mismatch"),
        &transform_sequence,
    );

    Ok(Some(MetamorphicResult {
        outputs_match,
        one_pass_one_fail,
        mismatch_kind,
        mismatch_signature,
        transform_sequence,
        transformed_circuit_path: variant_path,
    }))
}

fn flatten_witness_values(v: &Value) -> anyhow::Result<Vec<String>> {
    let arr_opt = match v {
        Value::Array(arr) => Some(arr),
        Value::Object(map) => map.get("witness").and_then(|w| w.as_array()),
        _ => None,
    };
    let arr = arr_opt.ok_or_else(|| anyhow::anyhow!("unexpected witness json shape"))?;
    Ok(arr.iter().map(value_to_string).collect())
}

fn value_to_string(v: &Value) -> String {
    match v {
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        Value::Array(a) => format!(
            "[{}]",
            a.iter().map(value_to_string).collect::<Vec<_>>().join(",")
        ),
        Value::Object(_) => "<object>".to_string(),
    }
}

fn first_witness_mismatch_message(base: &[String], transformed: &[String]) -> String {
    if base.len() != transformed.len() {
        return format!(
            "witness length mismatch: base={} transformed={}",
            base.len(),
            transformed.len()
        );
    }
    for (idx, (a, b)) in base.iter().zip(transformed.iter()).enumerate() {
        if a != b {
            return format!(
                "witness mismatch at index {}: base={} transformed={}",
                idx, a, b
            );
        }
    }
    "witness mismatch detected".to_string()
}

fn result_message(run: &anyhow::Result<circom::CircomRunResult>) -> String {
    match run {
        Ok(_) => "pass".to_string(),
        Err(e) => e.to_string(),
    }
}

fn write_transformed_variant(
    original_circuit_path: &Path,
    circuit_hash: &str,
    seed: u64,
    test_index: u64,
    transformed_src: &str,
) -> anyhow::Result<PathBuf> {
    let stem = original_circuit_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "circuit".to_string());

    let dir = crate::paths::tmp_dir()
        .join("metamorphic")
        .join(circuit_hash)
        .join(seed.to_string())
        .join(test_index.to_string());
    crate::paths::ensure_dir(&dir)?;

    let out_path = dir.join(format!("{}_metamorphic.circom", stem));
    std::fs::write(&out_path, transformed_src)
        .with_context(|| format!("write transformed circuit {}", out_path.display()))?;
    Ok(out_path)
}

#[cfg(test)]
mod tests {
    use super::{first_witness_mismatch_message, flatten_witness_values};
    use serde_json::json;

    #[test]
    fn flatten_witness_values_accepts_array_shape() {
        let v = json!(["1", "2", "3"]);
        let flat = flatten_witness_values(&v).expect("flatten");
        assert_eq!(flat, vec!["1", "2", "3"]);
    }

    #[test]
    fn flatten_witness_values_accepts_object_shape() {
        let v = json!({"witness":["5","8"]});
        let flat = flatten_witness_values(&v).expect("flatten");
        assert_eq!(flat, vec!["5", "8"]);
    }

    #[test]
    fn first_witness_mismatch_reports_index() {
        let msg =
            first_witness_mismatch_message(&["1".into(), "3".into()], &["1".into(), "4".into()]);
        assert!(msg.contains("index 1"));
    }
}
