use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashSet;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DdminStats {
    pub rounds: u32,
    pub candidates_tested: u32,
    pub candidates_accepted: u32,
}

pub fn candidate_reductions(input: &Value, max_candidates: usize) -> Vec<Value> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    if let Value::Object(map) = input {
        push_dedup(&mut out, &mut seen, Value::Object(Map::new()));

        // Whole-object simplification pass.
        let mut simplified = map.clone();
        for (k, v) in map {
            simplified.insert(k.clone(), shrink_scalar(v));
        }
        push_dedup(&mut out, &mut seen, Value::Object(simplified));

        let keys = sorted_keys(map);
        for key in &keys {
            // Drop a field.
            if map.len() > 1 {
                let mut m = map.clone();
                m.remove(key);
                push_dedup(&mut out, &mut seen, Value::Object(m));
            }

            // Replace field with common boundary values.
            for boundary in boundary_values_for(map.get(key).unwrap_or(&Value::Null)) {
                let mut m = map.clone();
                m.insert(key.clone(), boundary);
                push_dedup(&mut out, &mut seen, Value::Object(m));
            }

            // Scalar shrink pass.
            let mut m = map.clone();
            m.insert(
                key.clone(),
                shrink_scalar(map.get(key).unwrap_or(&Value::Null)),
            );
            push_dedup(&mut out, &mut seen, Value::Object(m));
        }
    } else {
        push_dedup(&mut out, &mut seen, Value::Null);
        push_dedup(&mut out, &mut seen, shrink_scalar(input));
    }

    if out.len() > max_candidates {
        out.truncate(max_candidates);
    }
    out
}

fn sorted_keys(map: &Map<String, Value>) -> Vec<String> {
    let mut keys = map.keys().cloned().collect::<Vec<_>>();
    keys.sort();
    keys
}

fn push_dedup(out: &mut Vec<Value>, seen: &mut HashSet<String>, v: Value) {
    if let Ok(key) = serde_json::to_string(&v) {
        if seen.insert(key) {
            out.push(v);
        }
    }
}

fn shrink_scalar(v: &Value) -> Value {
    match v {
        Value::String(s) => {
            if let Ok(n) = s.parse::<i128>() {
                let shrunk = shrink_i128(n);
                Value::String(shrunk.to_string())
            } else {
                Value::String(String::new())
            }
        }
        Value::Number(n) => {
            if let Some(u) = n.as_u64() {
                Value::String((u / 2).to_string())
            } else {
                Value::String("0".to_string())
            }
        }
        Value::Bool(_) => Value::Bool(false),
        Value::Array(_) => Value::Array(Vec::new()),
        Value::Object(_) => Value::Object(Map::new()),
        Value::Null => Value::Null,
    }
}

fn boundary_values_for(v: &Value) -> Vec<Value> {
    let mut vals = vec![
        Value::String("0".to_string()),
        Value::String("1".to_string()),
        Value::String("2".to_string()),
        Value::String("-1".to_string()),
        Value::String("255".to_string()),
        Value::String("65535".to_string()),
    ];

    match v {
        Value::String(s) => {
            if let Ok(n) = s.parse::<i128>() {
                vals.push(Value::String(shrink_i128(n).to_string()));
                vals.push(Value::String(n.saturating_sub(1).to_string()));
                vals.push(Value::String(n.saturating_add(1).to_string()));
            }
        }
        Value::Number(n) => {
            if let Some(u) = n.as_u64() {
                vals.push(Value::String((u / 2).to_string()));
            }
        }
        _ => {}
    }

    vals
}

fn shrink_i128(n: i128) -> i128 {
    if n == 0 {
        return 0;
    }
    if n == 1 || n == -1 {
        return 0;
    }
    n / 2
}
