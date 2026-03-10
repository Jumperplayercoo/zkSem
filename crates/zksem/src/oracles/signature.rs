use sha2::{Digest, Sha256};

pub fn make_failure_signature(
    circuit_hash: &str,
    outcome_kind: &str,
    message: &str,
    extra_lines: &[String],
) -> String {
    let normalized = normalize_message(message, 6, 220);
    let mut key = String::new();
    key.push_str(circuit_hash);
    key.push('|');
    key.push_str(outcome_kind);
    key.push('|');
    key.push_str(&normalized);

    if !extra_lines.is_empty() {
        key.push('|');
        for line in extra_lines {
            key.push_str(&sanitize_path_noise(line));
            key.push('|');
        }
    }

    let mut hasher = Sha256::new();
    hasher.update(key.as_bytes());
    hex::encode(hasher.finalize())
}

fn normalize_message(message: &str, max_lines: usize, max_line_len: usize) -> String {
    message
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(sanitize_path_noise)
        .take(max_lines)
        .map(|line| {
            if line.len() <= max_line_len {
                line
            } else {
                line[..max_line_len].to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" || ")
}

fn sanitize_path_noise(line: &str) -> String {
    let out = line.replace('\\', "/");
    sanitize_tokenized_paths(&out)
}

fn sanitize_tokenized_paths(line: &str) -> String {
    line.split_whitespace()
        .map(normalize_wrapped_token)
        .collect::<Vec<_>>()
        .join(" ")
}

fn normalize_wrapped_token(token: &str) -> String {
    if token.is_empty() {
        return String::new();
    }
    let bytes = token.as_bytes();
    let mut left = 0usize;
    while left < bytes.len() && is_prefix_wrapper(bytes[left]) {
        left += 1;
    }
    let mut right = bytes.len();
    while right > left && is_suffix_wrapper(bytes[right - 1]) {
        right -= 1;
    }
    if left >= right {
        return token.to_string();
    }

    let core = &token[left..right];
    if let Some(replacement) = normalize_core_token(core) {
        format!("{}{}{}", &token[..left], replacement, &token[right..])
    } else {
        token.to_string()
    }
}

fn normalize_core_token(core: &str) -> Option<String> {
    let tmp_collapsed = collapse_tmp_work_path(core);
    if tmp_collapsed != core {
        return Some(tmp_collapsed);
    }

    let lower = core.to_ascii_lowercase();
    if lower.contains(".circom") {
        return Some("<CIRCUIT>".to_string());
    }
    if lower.contains(".r1cs")
        || lower.contains(".wtns")
        || lower.contains(".wasm")
        || lower.contains(".sym")
        || lower.contains("witness.export.json")
        || lower.contains("input.json")
    {
        return Some("<ARTIFACT>".to_string());
    }
    if looks_absolute_path(core) {
        return Some("<ABS_PATH>".to_string());
    }

    None
}

fn collapse_tmp_work_path(core: &str) -> String {
    let Some(idx) = core.find("/out/tmp/") else {
        return core.to_string();
    };
    let suffix_start = idx + "/out/tmp/".len();
    let mut parts = core[suffix_start..].split('/').collect::<Vec<_>>();
    if parts.len() < 3 {
        return core.to_string();
    }
    parts[0] = "<circuit_hash>";
    parts[1] = "<seed>";
    parts[2] = "<test_index>";
    format!("out/tmp/{}", parts.join("/"))
}

fn looks_absolute_path(core: &str) -> bool {
    let bytes = core.as_bytes();
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'/' {
        return true;
    }
    core.starts_with("/home/")
        || core.starts_with("/Users/")
        || core.starts_with("/tmp/")
        || core.starts_with("/var/")
}

fn is_prefix_wrapper(b: u8) -> bool {
    matches!(b, b'"' | b'\'' | b'(' | b'[' | b'{' | b'<')
}

fn is_suffix_wrapper(b: u8) -> bool {
    matches!(b, b'"' | b'\'' | b')' | b']' | b'}' | b'>' | b',' | b';')
}

#[cfg(test)]
mod tests {
    use super::sanitize_path_noise;

    #[test]
    fn sanitizes_absolute_circuit_path() {
        let line = "error at C:\\repo\\zkSem\\benchmarks\\known_bugs\\circuits\\foo.circom:12:9";
        let out = sanitize_path_noise(line);
        assert!(out.contains("<CIRCUIT>"));
        assert!(!out.contains("C:/repo/zkSem"));
    }

    #[test]
    fn sanitizes_artifact_path() {
        let line = "snarkjs failed on C:/repo/zkSem/out/tmp/abc/1/2/circuit.r1cs";
        let out = sanitize_path_noise(line);
        assert!(out.contains("out/tmp/<circuit_hash>/<seed>/<test_index>/circuit.r1cs"));
    }

    #[test]
    fn preserves_non_path_message() {
        let line = "Assert Failed at line 22";
        assert_eq!(sanitize_path_noise(line), line);
    }
}
