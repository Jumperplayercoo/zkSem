#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstraintClass {
    AssertFailed,
    CompileError,
    WitnessError,
    UnsatisfiedConstraint,
    Unknown,
}

#[derive(Debug, Clone)]
pub struct StaticFinding {
    pub category: String,
    pub message: String,
    pub evidence: Vec<String>,
}

pub fn classify_message(msg: &str) -> ConstraintClass {
    let lower = msg.to_ascii_lowercase();
    if lower.contains("assert failed") {
        ConstraintClass::AssertFailed
    } else if lower.contains("error at")
        || lower.contains("parse error")
        || lower.contains("non quadratic")
        || lower.contains("error[T")
    {
        ConstraintClass::CompileError
    } else if lower.contains("witness") || lower.contains("wasm") {
        ConstraintClass::WitnessError
    } else if lower.contains("constraint doesn't match") || lower.contains("invalid witness") {
        ConstraintClass::UnsatisfiedConstraint
    } else {
        ConstraintClass::Unknown
    }
}

pub fn scan_circuit_for_findings(circuit_src: &str) -> Vec<StaticFinding> {
    let mut findings = Vec::new();
    let lines = circuit_src.lines().map(str::to_string).collect::<Vec<_>>();

    findings.extend(find_assigned_not_constrained(&lines));
    findings.extend(find_missing_booleanity_constraints(&lines));
    findings.extend(find_unchecked_comparator_outputs(&lines));
    findings.extend(find_unused_public_inputs(&lines));
    findings.extend(find_less_than_without_explicit_range_checks(&lines));
    findings.extend(find_sensitive_inputs_without_range_checks(&lines));

    findings
}

fn find_assigned_not_constrained(lines: &[String]) -> Vec<StaticFinding> {
    let mut out = Vec::new();

    for line in lines {
        let t = strip_line_comment(line).trim().to_string();
        if t.is_empty() || !t.contains("<--") || !t.ends_with(';') {
            continue;
        }
        let (lhs_raw, rhs_raw) = match t.trim_end_matches(';').split_once("<--") {
            Some(v) => v,
            None => continue,
        };
        let lhs = lhs_raw.trim();
        let rhs_norm = normalize_expr(rhs_raw.trim());
        if lhs.is_empty() {
            continue;
        }

        let mut constrained_to_expression = false;
        for probe in lines {
            let p = strip_line_comment(probe).trim().to_string();
            if p.is_empty() {
                continue;
            }
            if p.contains("===") {
                if let Some((a, b)) = p.trim_end_matches(';').split_once("===") {
                    let a_norm = normalize_expr(a.trim());
                    let b_norm = normalize_expr(b.trim());
                    if (a_norm == lhs && b_norm == rhs_norm)
                        || (a_norm == rhs_norm && b_norm == lhs)
                    {
                        constrained_to_expression = true;
                        break;
                    }
                }
            }
            if p.contains("<==") {
                if let Some((a, b)) = p.trim_end_matches(';').split_once("<==") {
                    let a_norm = normalize_expr(a.trim());
                    let b_norm = normalize_expr(b.trim());
                    if a_norm == lhs && b_norm == rhs_norm {
                        constrained_to_expression = true;
                        break;
                    }
                }
            }
        }

        if !constrained_to_expression {
            out.push(StaticFinding {
                category: "assigned_not_constrained".to_string(),
                message: format!(
                    "Signal `{}` uses `<--` but no explicit constraint ties it to `{}`",
                    lhs, rhs_norm
                ),
                evidence: vec![t],
            });
        }
    }

    out
}

fn find_missing_booleanity_constraints(lines: &[String]) -> Vec<StaticFinding> {
    let mut out = Vec::new();
    let input_names = parse_signal_inputs(lines);
    for name in input_names {
        if !looks_boolean_like(&name) {
            continue;
        }
        if has_booleanity_constraint(lines, &name) {
            continue;
        }
        if !is_used_in_arithmetic(lines, &name) {
            continue;
        }
        out.push(StaticFinding {
            category: "mismatching_bit_lengths".to_string(),
            message: format!(
                "Input `{}` looks like a selector/bit but no booleanity constraint (`{} * ({} - 1) === 0`) was found",
                name, name, name
            ),
            evidence: vec![format!("signal input {};", name)],
        });
    }
    out
}

fn find_unchecked_comparator_outputs(lines: &[String]) -> Vec<StaticFinding> {
    let mut out = Vec::new();

    for line in lines {
        let t = strip_line_comment(line).trim().to_string();
        if !t.starts_with("component ") || !t.contains('=') || !t.ends_with(';') {
            continue;
        }
        let rest = t.trim_start_matches("component ").trim_end_matches(';');
        let (alias_raw, ctor_raw) = match rest.split_once('=') {
            Some(v) => v,
            None => continue,
        };
        let alias = alias_raw.trim();
        let ctor = ctor_raw.trim();
        if !(ctor.starts_with("LessThan(")
            || ctor.starts_with("BigLessThan(")
            || ctor.starts_with("GreaterThan(")
            || ctor.starts_with("IsEqual("))
        {
            continue;
        }

        let out_ref = format!("{}.out", alias);
        let mut checked = false;
        for probe in lines {
            let p = strip_line_comment(probe);
            if !p.contains(&out_ref) {
                continue;
            }
            let t = p.trim();
            if t.contains("===") || t.contains("<==") || t.contains("<--") {
                checked = true;
                break;
            }
        }
        if !checked {
            out.push(StaticFinding {
                category: "missing_output_check".to_string(),
                message: format!(
                    "Comparator output `{}` is never constrained or consumed",
                    out_ref
                ),
                evidence: vec![line.trim().to_string()],
            });
        }
    }

    out
}

fn find_unused_public_inputs(lines: &[String]) -> Vec<StaticFinding> {
    let mut out = Vec::new();
    let src = lines
        .iter()
        .map(|l| strip_line_comment(l))
        .collect::<Vec<_>>()
        .join("\n");

    for name in parse_signal_inputs(lines) {
        let count = count_identifier_occurrences(&src, &name);
        if count <= 1 {
            out.push(StaticFinding {
                category: "unused_public_input".to_string(),
                message: format!("Input `{}` appears unused outside declaration", name),
                evidence: vec![format!("signal input {};", name)],
            });
        }
    }

    out
}

fn find_less_than_without_explicit_range_checks(lines: &[String]) -> Vec<StaticFinding> {
    let src = lines
        .iter()
        .map(|l| strip_line_comment(l))
        .collect::<Vec<_>>()
        .join("\n");
    if src.contains("LessThan(") && !src.contains("Num2Bits(") {
        return vec![StaticFinding {
            category: "mismatching_bit_lengths".to_string(),
            message: "Circuit uses LessThan(...) but no Num2Bits(...) range check was detected"
                .to_string(),
            evidence: vec!["LessThan(".to_string()],
        }];
    }
    Vec::new()
}

fn find_sensitive_inputs_without_range_checks(lines: &[String]) -> Vec<StaticFinding> {
    let mut findings = Vec::new();
    let input_names = parse_signal_inputs(lines);
    let num2bits_aliases = collect_component_aliases(lines, &["Num2Bits("]);

    for name in input_names {
        if !looks_range_sensitive(&name) {
            continue;
        }
        if input_has_explicit_range_check(lines, &name, &num2bits_aliases) {
            continue;
        }
        findings.push(StaticFinding {
            category: "arithmetic_overflow_underflow".to_string(),
            message: format!(
                "Input `{}` appears range-sensitive but no explicit field/bit-length check was found",
                name
            ),
            evidence: vec![format!("signal input {};", name)],
        });
    }

    findings
}

fn parse_signal_inputs(lines: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for line in lines {
        let t = strip_line_comment(line).trim().to_string();
        if !t.starts_with("signal input ") {
            continue;
        }
        let rest = t.trim_start_matches("signal input ").trim();
        let token = rest
            .split([';', '[', ' ', '\t'])
            .find(|p| !p.is_empty())
            .unwrap_or("");
        if !token.is_empty() {
            out.push(token.to_string());
        }
    }
    out
}

fn looks_boolean_like(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n == "s"
        || n.contains("flag")
        || n.contains("bool")
        || n.contains("bit")
        || n.contains("sel")
        || n.contains("switch")
}

fn looks_range_sensitive(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("nullifier")
        || n.contains("group")
        || n.ends_with("id")
        || n.contains("index")
        || n.contains("leaf")
        || n.contains("root")
        || n.contains("amount")
        || n.contains("balance")
        || n.contains("max")
        || n.contains("value")
}

fn has_booleanity_constraint(lines: &[String], name: &str) -> bool {
    let flat = lines
        .iter()
        .map(|l| normalize_expr(strip_line_comment(l)))
        .collect::<Vec<_>>()
        .join(";");
    let a = format!("{}*({}-1)===0", name, name);
    let b = format!("0==={}*({}-1)", name, name);
    flat.contains(&a) || flat.contains(&b)
}

fn is_used_in_arithmetic(lines: &[String], name: &str) -> bool {
    let needle_mul_left = format!("{}*", name);
    let needle_mul_right = format!("*{}", name);
    let needle_sub = format!("{}-", name);
    let needle_add = format!("+{}", name);
    for line in lines {
        let t = normalize_expr(strip_line_comment(line));
        if t.contains(&needle_mul_left)
            || t.contains(&needle_mul_right)
            || t.contains(&needle_sub)
            || t.contains(&needle_add)
        {
            return true;
        }
    }
    false
}

fn collect_component_aliases(lines: &[String], ctor_prefixes: &[&str]) -> Vec<String> {
    let mut aliases = Vec::new();
    for line in lines {
        let t = strip_line_comment(line).trim().to_string();
        if !t.starts_with("component ") || !t.contains('=') || !t.ends_with(';') {
            continue;
        }
        let rest = t.trim_start_matches("component ").trim_end_matches(';');
        let (alias_raw, ctor_raw) = match rest.split_once('=') {
            Some(v) => v,
            None => continue,
        };
        let ctor = ctor_raw.trim();
        if ctor_prefixes.iter().any(|p| ctor.starts_with(p)) {
            aliases.push(alias_raw.trim().to_string());
        }
    }
    aliases
}

fn input_has_explicit_range_check(
    lines: &[String],
    input_name: &str,
    num2bits_aliases: &[String],
) -> bool {
    let src = lines
        .iter()
        .map(|l| strip_line_comment(l))
        .collect::<Vec<_>>()
        .join("\n");

    if src.contains("LessThan(") && src.contains(input_name) {
        return true;
    }

    for alias in num2bits_aliases {
        let direct = format!("{}.in<=={}", alias, input_name);
        let spaced = format!("{}.in <== {}", alias, input_name);
        let flat = normalize_expr(&src);
        if flat.contains(&normalize_expr(&direct)) || flat.contains(&normalize_expr(&spaced)) {
            return true;
        }
    }

    false
}

fn count_identifier_occurrences(src: &str, ident: &str) -> usize {
    let mut count = 0usize;
    let mut token = String::new();
    for ch in src.chars() {
        if is_ident_char(ch) {
            token.push(ch);
        } else if !token.is_empty() {
            if token == ident {
                count += 1;
            }
            token.clear();
        }
    }
    if !token.is_empty() && token == ident {
        count += 1;
    }
    count
}

fn normalize_expr(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect::<String>()
}

fn strip_line_comment(s: &str) -> &str {
    if let Some(idx) = s.find("//") {
        &s[..idx]
    } else {
        s
    }
}

fn is_ident_char(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphanumeric()
}
