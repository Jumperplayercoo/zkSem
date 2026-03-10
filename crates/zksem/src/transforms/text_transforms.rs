use anyhow::anyhow;
use rand::{rngs::StdRng, Rng, SeedableRng};

pub trait Transform {
    fn name(&self) -> &'static str;
    fn apply(&self, circom_src: &str) -> anyhow::Result<String>;
}

pub fn default_transforms() -> Vec<Box<dyn Transform + Send + Sync>> {
    vec![
        Box::new(StripLineCommentsTransform),
        Box::new(NormalizeTrailingWhitespaceTransform),
        Box::new(ParenthesizeConstraintSidesTransform),
        Box::new(SwapEqSidesTransform),
        Box::new(SwapSimpleAddOperandsTransform),
        Box::new(SwapSimpleMulOperandsTransform),
        Box::new(AddZeroToAssignmentRhsTransform),
        Box::new(MultiplyAssignmentRhsByOneTransform),
        Box::new(AddOneSubOneToAssignmentRhsTransform),
        Box::new(AddZeroToConstraintSidesTransform),
        Box::new(MultiplyConstraintSidesByOneTransform),
        Box::new(ReorderIndependentConstraintsTransform),
        Box::new(RenameTmpSignalTransform),
        Box::new(RenameComponentAliasTransform),
        Box::new(WrapAssignmentRhsTransform),
        Box::new(InlineTrivialAliasTransform),
    ]
}

pub fn apply_transform_sequence(
    circom_src: &str,
    seed: u64,
    test_index: u64,
    transforms: &[Box<dyn Transform + Send + Sync>],
) -> anyhow::Result<(String, Vec<String>)> {
    let mut rng = StdRng::seed_from_u64(seed ^ test_index.rotate_left(7) ^ 0x6A09E667F3BCC909);
    let mut current = circom_src.to_string();
    let mut applied = Vec::new();
    let max_steps = 2 + (rng.gen_range(0..100) > 75) as usize;

    for _ in 0..max_steps {
        if transforms.is_empty() {
            break;
        }
        let idx = rng.gen_range(0..transforms.len());
        let t = &transforms[idx];
        let next = t.apply(&current)?;
        if next != current {
            current = next;
            applied.push(t.name().to_string());
        }
    }

    Ok((current, applied))
}

pub struct StripLineCommentsTransform;
impl Transform for StripLineCommentsTransform {
    fn name(&self) -> &'static str {
        "StripLineComments"
    }

    fn apply(&self, circom_src: &str) -> anyhow::Result<String> {
        let mut changed = false;
        let lines = circom_src
            .lines()
            .map(|line| {
                if let Some(idx) = line.find("//") {
                    changed = true;
                    line[..idx].trim_end().to_string()
                } else {
                    line.to_string()
                }
            })
            .collect::<Vec<_>>();
        if !changed {
            return Ok(circom_src.to_string());
        }
        Ok(lines.join("\n") + "\n")
    }
}

pub struct NormalizeTrailingWhitespaceTransform;
impl Transform for NormalizeTrailingWhitespaceTransform {
    fn name(&self) -> &'static str {
        "NormalizeTrailingWhitespace"
    }

    fn apply(&self, circom_src: &str) -> anyhow::Result<String> {
        let mut changed = false;
        let mut out = String::with_capacity(circom_src.len());
        for line in circom_src.lines() {
            let trimmed = line.trim_end();
            if trimmed.len() != line.len() {
                changed = true;
            }
            out.push_str(trimmed);
            out.push('\n');
        }
        if changed {
            Ok(out)
        } else {
            Ok(circom_src.to_string())
        }
    }
}

pub struct ParenthesizeConstraintSidesTransform;
impl Transform for ParenthesizeConstraintSidesTransform {
    fn name(&self) -> &'static str {
        "ParenthesizeConstraintSides"
    }

    fn apply(&self, circom_src: &str) -> anyhow::Result<String> {
        let mut changed = false;
        let mut out = Vec::new();
        for line in circom_src.lines() {
            let trimmed = line.trim();
            if trimmed.contains("===") && trimmed.ends_with(';') {
                if let Some((lhs, rhs)) = trimmed.trim_end_matches(';').split_once("===") {
                    let lhs = lhs.trim();
                    let rhs = rhs.trim();
                    if !lhs.starts_with('(') || !rhs.starts_with('(') {
                        out.push(format!("{}({}) === ({});", leading_ws(line), lhs, rhs));
                        changed = true;
                        continue;
                    }
                }
            }
            out.push(line.to_string());
        }
        if changed {
            Ok(out.join("\n") + "\n")
        } else {
            Ok(circom_src.to_string())
        }
    }
}

pub struct SwapEqSidesTransform;
impl Transform for SwapEqSidesTransform {
    fn name(&self) -> &'static str {
        "SwapEqSides"
    }

    fn apply(&self, circom_src: &str) -> anyhow::Result<String> {
        let mut changed = false;
        let mut out = Vec::new();
        for line in circom_src.lines() {
            let trimmed = line.trim();
            if trimmed.contains("===")
                && trimmed.ends_with(';')
                && !trimmed.contains("for(")
                && !trimmed.contains("if(")
            {
                let parts: Vec<&str> = trimmed.trim_end_matches(';').splitn(2, "===").collect();
                if parts.len() == 2 {
                    let lhs = parts[0].trim();
                    let rhs = parts[1].trim();
                    out.push(format!("{}{} === {};", leading_ws(line), rhs, lhs));
                    changed = true;
                    continue;
                }
            }
            out.push(line.to_string());
        }

        if changed {
            Ok(out.join("\n") + "\n")
        } else {
            Ok(circom_src.to_string())
        }
    }
}

pub struct SwapSimpleMulOperandsTransform;
impl Transform for SwapSimpleMulOperandsTransform {
    fn name(&self) -> &'static str {
        "SwapSimpleMulOperands"
    }

    fn apply(&self, circom_src: &str) -> anyhow::Result<String> {
        let mut changed = false;
        let mut out = Vec::new();
        for line in circom_src.lines() {
            let mut rewritten = line.to_string();
            for op in ["<==", "<--", "==="] {
                let trimmed = line.trim();
                if !trimmed.contains(op) || !trimmed.ends_with(';') {
                    continue;
                }
                let parts: Vec<&str> = trimmed.trim_end_matches(';').splitn(2, op).collect();
                if parts.len() != 2 {
                    continue;
                }
                let lhs = parts[0].trim();
                let rhs = parts[1].trim();
                if let Some((a, b)) = parse_simple_mul(rhs) {
                    rewritten = format!("{}{} {} {} * {};", leading_ws(line), lhs, op, b, a);
                    changed = true;
                }
            }
            out.push(rewritten);
        }

        if changed {
            Ok(out.join("\n") + "\n")
        } else {
            Ok(circom_src.to_string())
        }
    }
}

pub struct SwapSimpleAddOperandsTransform;
impl Transform for SwapSimpleAddOperandsTransform {
    fn name(&self) -> &'static str {
        "SwapSimpleAddOperands"
    }

    fn apply(&self, circom_src: &str) -> anyhow::Result<String> {
        let mut changed = false;
        let mut out = Vec::new();
        for line in circom_src.lines() {
            let mut rewritten = line.to_string();
            for op in ["<==", "<--", "==="] {
                let trimmed = line.trim();
                if !trimmed.contains(op) || !trimmed.ends_with(';') {
                    continue;
                }
                let parts: Vec<&str> = trimmed.trim_end_matches(';').splitn(2, op).collect();
                if parts.len() != 2 {
                    continue;
                }
                let lhs = parts[0].trim();
                let rhs = parts[1].trim();
                if let Some((a, b)) = parse_simple_add(rhs) {
                    rewritten = format!("{}{} {} {} + {};", leading_ws(line), lhs, op, b, a);
                    changed = true;
                }
            }
            out.push(rewritten);
        }

        if changed {
            Ok(out.join("\n") + "\n")
        } else {
            Ok(circom_src.to_string())
        }
    }
}

pub struct AddZeroToAssignmentRhsTransform;
impl Transform for AddZeroToAssignmentRhsTransform {
    fn name(&self) -> &'static str {
        "AddZeroToAssignmentRhs"
    }

    fn apply(&self, circom_src: &str) -> anyhow::Result<String> {
        let mut changed = false;
        let mut out = Vec::new();
        for line in circom_src.lines() {
            let trimmed = line.trim();
            if trimmed.contains("<==") && trimmed.ends_with(';') && !trimmed.contains("+ 0") {
                if let Some((lhs, rhs)) = trimmed.trim_end_matches(';').split_once("<==") {
                    let lhs = lhs.trim();
                    let rhs = rhs.trim();
                    out.push(format!("{}{} <== ({}) + 0;", leading_ws(line), lhs, rhs));
                    changed = true;
                    continue;
                }
            }
            out.push(line.to_string());
        }
        if changed {
            Ok(out.join("\n") + "\n")
        } else {
            Ok(circom_src.to_string())
        }
    }
}

pub struct MultiplyAssignmentRhsByOneTransform;
impl Transform for MultiplyAssignmentRhsByOneTransform {
    fn name(&self) -> &'static str {
        "MultiplyAssignmentRhsByOne"
    }

    fn apply(&self, circom_src: &str) -> anyhow::Result<String> {
        let mut changed = false;
        let mut out = Vec::new();
        for line in circom_src.lines() {
            let trimmed = line.trim();
            if trimmed.contains("<==") && trimmed.ends_with(';') && !trimmed.contains("* 1") {
                if let Some((lhs, rhs)) = trimmed.trim_end_matches(';').split_once("<==") {
                    let lhs = lhs.trim();
                    let rhs = rhs.trim();
                    out.push(format!("{}{} <== ({}) * 1;", leading_ws(line), lhs, rhs));
                    changed = true;
                    continue;
                }
            }
            out.push(line.to_string());
        }
        if changed {
            Ok(out.join("\n") + "\n")
        } else {
            Ok(circom_src.to_string())
        }
    }
}

pub struct AddOneSubOneToAssignmentRhsTransform;
impl Transform for AddOneSubOneToAssignmentRhsTransform {
    fn name(&self) -> &'static str {
        "AddOneSubOneToAssignmentRhs"
    }

    fn apply(&self, circom_src: &str) -> anyhow::Result<String> {
        let mut changed = false;
        let mut out = Vec::new();
        for line in circom_src.lines() {
            let trimmed = line.trim();
            if trimmed.contains("<==")
                && trimmed.ends_with(';')
                && !trimmed.contains("+ 1")
                && !trimmed.contains("- 1")
            {
                if let Some((lhs, rhs)) = trimmed.trim_end_matches(';').split_once("<==") {
                    let lhs = lhs.trim();
                    let rhs = rhs.trim();
                    out.push(format!(
                        "{}{} <== (({}) + 1) - 1;",
                        leading_ws(line),
                        lhs,
                        rhs
                    ));
                    changed = true;
                    continue;
                }
            }
            out.push(line.to_string());
        }
        if changed {
            Ok(out.join("\n") + "\n")
        } else {
            Ok(circom_src.to_string())
        }
    }
}

pub struct AddZeroToConstraintSidesTransform;
impl Transform for AddZeroToConstraintSidesTransform {
    fn name(&self) -> &'static str {
        "AddZeroToConstraintSides"
    }

    fn apply(&self, circom_src: &str) -> anyhow::Result<String> {
        let mut changed = false;
        let mut out = Vec::new();
        for line in circom_src.lines() {
            let trimmed = line.trim();
            if trimmed.contains("===") && trimmed.ends_with(';') {
                if let Some((lhs, rhs)) = trimmed.trim_end_matches(';').split_once("===") {
                    let lhs = lhs.trim();
                    let rhs = rhs.trim();
                    out.push(format!(
                        "{}({} + 0) === ({} + 0);",
                        leading_ws(line),
                        lhs,
                        rhs
                    ));
                    changed = true;
                    continue;
                }
            }
            out.push(line.to_string());
        }
        if changed {
            Ok(out.join("\n") + "\n")
        } else {
            Ok(circom_src.to_string())
        }
    }
}

pub struct MultiplyConstraintSidesByOneTransform;
impl Transform for MultiplyConstraintSidesByOneTransform {
    fn name(&self) -> &'static str {
        "MultiplyConstraintSidesByOne"
    }

    fn apply(&self, circom_src: &str) -> anyhow::Result<String> {
        let mut changed = false;
        let mut out = Vec::new();
        for line in circom_src.lines() {
            let trimmed = line.trim();
            if trimmed.contains("===") && trimmed.ends_with(';') {
                if let Some((lhs, rhs)) = trimmed.trim_end_matches(';').split_once("===") {
                    let lhs = lhs.trim();
                    let rhs = rhs.trim();
                    out.push(format!(
                        "{}({} * 1) === ({} * 1);",
                        leading_ws(line),
                        lhs,
                        rhs
                    ));
                    changed = true;
                    continue;
                }
            }
            out.push(line.to_string());
        }
        if changed {
            Ok(out.join("\n") + "\n")
        } else {
            Ok(circom_src.to_string())
        }
    }
}

pub struct ReorderIndependentConstraintsTransform;
impl Transform for ReorderIndependentConstraintsTransform {
    fn name(&self) -> &'static str {
        "ReorderIndependentConstraints"
    }

    fn apply(&self, circom_src: &str) -> anyhow::Result<String> {
        let mut lines = circom_src
            .lines()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        let mut changed = false;

        let mut i = 0usize;
        while i < lines.len() {
            if is_pure_constraint_line(&lines[i]) {
                let start = i;
                while i < lines.len() && is_pure_constraint_line(&lines[i]) {
                    i += 1;
                }
                let end = i;
                if end - start >= 2 {
                    let mut block = lines[start..end].to_vec();
                    let original = block.clone();
                    block.sort();
                    if block != original {
                        lines.splice(start..end, block.into_iter());
                        changed = true;
                    }
                }
            } else {
                i += 1;
            }
        }

        if changed {
            Ok(lines.join("\n") + "\n")
        } else {
            Ok(circom_src.to_string())
        }
    }
}

pub struct RenameTmpSignalTransform;
impl Transform for RenameTmpSignalTransform {
    fn name(&self) -> &'static str {
        "RenameLocalTmpSignals"
    }

    fn apply(&self, circom_src: &str) -> anyhow::Result<String> {
        let mut src = circom_src.to_string();
        let mut changed = false;

        for candidate in ["tmp", "prod", "acc", "t", "mid", "aux"] {
            let decl = format!("signal {};", candidate);
            if src.contains(&decl) {
                let replacement = format!("{}_m", candidate);
                let next = replace_identifier(&src, candidate, &replacement);
                if next != src {
                    src = next;
                    changed = true;
                    break;
                }
            }
        }

        if changed {
            Ok(src)
        } else {
            Ok(circom_src.to_string())
        }
    }
}

pub struct RenameComponentAliasTransform;
impl Transform for RenameComponentAliasTransform {
    fn name(&self) -> &'static str {
        "RenameComponentAlias"
    }

    fn apply(&self, circom_src: &str) -> anyhow::Result<String> {
        let lines = circom_src
            .lines()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        for line in &lines {
            let trimmed = line.trim();
            if trimmed.starts_with("component ")
                && trimmed.contains(" = ")
                && trimmed.ends_with(';')
            {
                let rest = trimmed
                    .trim_start_matches("component ")
                    .trim_end_matches(';');
                if let Some((name, _rhs)) = rest.split_once('=') {
                    let old = name.trim();
                    if old.chars().all(is_ident_char) {
                        let new = format!("{}_alias", old);
                        let joined = lines.join("\n");
                        let updated = replace_identifier(&joined, old, &new);
                        if updated != joined {
                            return Ok(updated + "\n");
                        }
                    }
                }
            }
        }
        Ok(circom_src.to_string())
    }
}

pub struct WrapAssignmentRhsTransform;
impl Transform for WrapAssignmentRhsTransform {
    fn name(&self) -> &'static str {
        "WrapAssignmentRhs"
    }

    fn apply(&self, circom_src: &str) -> anyhow::Result<String> {
        let mut changed = false;
        let mut out = Vec::new();
        for line in circom_src.lines() {
            let mut rewritten = line.to_string();
            for op in ["<==", "<--"] {
                let trimmed = line.trim();
                if trimmed.contains(op) && trimmed.ends_with(';') {
                    let parts: Vec<&str> = trimmed.trim_end_matches(';').splitn(2, op).collect();
                    if parts.len() == 2 {
                        let lhs = parts[0].trim();
                        let rhs = parts[1].trim();
                        if !rhs.starts_with('(') || !rhs.ends_with(')') {
                            rewritten = format!("{}{} {} ({});", leading_ws(line), lhs, op, rhs);
                            changed = true;
                        }
                    }
                }
            }
            out.push(rewritten);
        }
        if changed {
            Ok(out.join("\n") + "\n")
        } else {
            Ok(circom_src.to_string())
        }
    }
}

pub struct InlineTrivialAliasTransform;
impl Transform for InlineTrivialAliasTransform {
    fn name(&self) -> &'static str {
        "InlineTrivialAlias"
    }

    fn apply(&self, circom_src: &str) -> anyhow::Result<String> {
        let lines = circom_src
            .lines()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        if lines.len() < 3 {
            return Ok(circom_src.to_string());
        }

        for i in 0..(lines.len() - 2) {
            let a = lines[i].trim();
            let b = lines[i + 1].trim();
            let c = lines[i + 2].trim();

            if !a.starts_with("signal ") || !a.ends_with(';') {
                continue;
            }
            let alias = a.trim_start_matches("signal ").trim_end_matches(';').trim();
            if !alias.chars().all(is_ident_char) {
                continue;
            }

            if !b.starts_with(alias) || !b.contains("<==") || !b.ends_with(';') {
                continue;
            }
            let expr = match b.split_once("<==") {
                Some((lhs, rhs)) if lhs.trim() == alias => rhs.trim().trim_end_matches(';').trim(),
                _ => continue,
            };

            if !c.contains("===") || !c.ends_with(';') {
                continue;
            }
            let (lhs, rhs) = match c.trim_end_matches(';').split_once("===") {
                Some(v) => v,
                None => continue,
            };
            if rhs.trim() != alias {
                continue;
            }

            let mut next = lines.clone();
            next.remove(i + 1);
            next[i + 1] = format!("{} === {};", lhs.trim(), expr);
            return Ok(next.join("\n") + "\n");
        }

        Ok(circom_src.to_string())
    }
}

fn is_pure_constraint_line(line: &str) -> bool {
    let t = line.trim();
    if !t.ends_with(';') || !t.contains("===") {
        return false;
    }
    for kw in [
        "signal ",
        "component ",
        "template ",
        "for",
        "if",
        "while",
        "function ",
        "include ",
    ] {
        if t.starts_with(kw) {
            return false;
        }
    }
    true
}

fn leading_ws(line: &str) -> &str {
    let idx = line
        .char_indices()
        .find(|(_, ch)| !ch.is_whitespace())
        .map(|(i, _)| i)
        .unwrap_or(line.len());
    &line[..idx]
}

fn replace_identifier(src: &str, old: &str, new: &str) -> String {
    if old == new {
        return src.to_string();
    }

    let mut out = String::with_capacity(src.len());
    let mut token = String::new();

    for ch in src.chars() {
        if is_ident_char(ch) {
            token.push(ch);
        } else {
            if !token.is_empty() {
                if token == old {
                    out.push_str(new);
                } else {
                    out.push_str(&token);
                }
                token.clear();
            }
            out.push(ch);
        }
    }
    if !token.is_empty() {
        if token == old {
            out.push_str(new);
        } else {
            out.push_str(&token);
        }
    }

    out
}

fn parse_simple_mul(expr: &str) -> Option<(String, String)> {
    let cleaned = expr.trim();
    if cleaned.is_empty() {
        return None;
    }
    if cleaned.contains('+')
        || cleaned.contains('-')
        || cleaned.contains('/')
        || cleaned.contains('%')
        || cleaned.contains("<<")
        || cleaned.contains(">>")
    {
        return None;
    }

    let parts = cleaned.split('*').map(str::trim).collect::<Vec<_>>();
    if parts.len() != 2 {
        return None;
    }

    let a = strip_single_paren(parts[0]);
    let b = strip_single_paren(parts[1]);
    if !is_simple_atom(a) || !is_simple_atom(b) {
        return None;
    }
    if a == b {
        return None;
    }
    Some((a.to_string(), b.to_string()))
}

fn parse_simple_add(expr: &str) -> Option<(String, String)> {
    let cleaned = expr.trim();
    if cleaned.is_empty() {
        return None;
    }
    if cleaned.contains('*')
        || cleaned.contains('-')
        || cleaned.contains('/')
        || cleaned.contains('%')
        || cleaned.contains("<<")
        || cleaned.contains(">>")
    {
        return None;
    }

    let parts = cleaned.split('+').map(str::trim).collect::<Vec<_>>();
    if parts.len() != 2 {
        return None;
    }

    let a = strip_single_paren(parts[0]);
    let b = strip_single_paren(parts[1]);
    if !is_simple_atom(a) || !is_simple_atom(b) {
        return None;
    }
    if a == b {
        return None;
    }
    Some((a.to_string(), b.to_string()))
}

fn strip_single_paren(s: &str) -> &str {
    let t = s.trim();
    if t.starts_with('(') && t.ends_with(')') && t.len() > 2 {
        &t[1..t.len() - 1]
    } else {
        t
    }
}

fn is_simple_atom(s: &str) -> bool {
    !s.is_empty()
        && s.chars().all(|ch| {
            ch.is_ascii_alphanumeric() || ch == '_' || ch == '[' || ch == ']' || ch == '.'
        })
}

fn is_ident_char(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphanumeric()
}

#[allow(dead_code)]
pub fn apply_named_transform(
    circom_src: &str,
    transform_name: &str,
    transforms: &[Box<dyn Transform + Send + Sync>],
) -> anyhow::Result<String> {
    for t in transforms {
        if t.name() == transform_name {
            return t.apply(circom_src);
        }
    }
    Err(anyhow!("unknown transform: {}", transform_name))
}
