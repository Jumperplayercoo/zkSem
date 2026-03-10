use anyhow::Context;
use std::fs;
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

pub fn out_dir() -> PathBuf {
    PathBuf::from("out")
}

pub fn logs_dir() -> PathBuf {
    out_dir().join("logs")
}

pub fn repro_dir() -> PathBuf {
    out_dir().join("reproducers")
}

pub fn tmp_dir() -> PathBuf {
    out_dir().join("tmp")
}

pub fn validate_dir() -> PathBuf {
    out_dir().join("validate")
}

/// Create the output directories if missing.
/// Call this ONCE at program start.
pub fn ensure_out_dirs() -> anyhow::Result<()> {
    fs::create_dir_all(logs_dir()).context("create out/logs")?;
    fs::create_dir_all(repro_dir()).context("create out/reproducers")?;
    fs::create_dir_all(tmp_dir()).context("create out/tmp")?;
    fs::create_dir_all(validate_dir()).context("create out/validate")?;
    Ok(())
}

/// Per-test work directory:
/// out/tmp/<circuit_hash>/<seed>/<test_index>/
pub fn test_work_dir(circuit_hash: &str, seed: u64, test_index: u64) -> PathBuf {
    tmp_dir()
        .join(circuit_hash)
        .join(seed.to_string())
        .join(test_index.to_string())
}

/// Helper to ensure any directory exists.
pub fn ensure_dir(p: &Path) -> anyhow::Result<()> {
    fs::create_dir_all(p).with_context(|| format!("create dir: {}", p.display()))?;
    Ok(())
}

pub fn daily_log_path() -> anyhow::Result<PathBuf> {
    let now = OffsetDateTime::now_utc();
    let day = format!("{:04}{:02}{:02}", now.year(), now.month() as u8, now.day());
    Ok(logs_dir().join(format!("zksem_{}.jsonl", day)))
}
