use anyhow::{anyhow, Context};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputSchema {
    pub fields: Vec<InputField>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputField {
    pub name: String,
    #[serde(rename = "type")]
    pub field_type: String,
    #[serde(default)]
    pub min: Option<Value>,
    #[serde(default)]
    pub max: Option<Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    U64,
    U128,
    Bool,
    FieldElement,
    Unknown,
}

impl InputField {
    pub fn kind(&self) -> FieldKind {
        match self.field_type.to_ascii_lowercase().as_str() {
            "u64" => FieldKind::U64,
            "u128" => FieldKind::U128,
            "bool" => FieldKind::Bool,
            "field" | "felt" | "fe" => FieldKind::FieldElement,
            _ => FieldKind::Unknown,
        }
    }

    pub fn min_u128(&self) -> u128 {
        parse_bound(&self.min).unwrap_or(0)
    }

    pub fn max_u128(&self) -> u128 {
        match self.kind() {
            FieldKind::U64 => parse_bound(&self.max).unwrap_or(u64::MAX as u128),
            FieldKind::Bool => 1,
            _ => parse_bound(&self.max).unwrap_or(DEFAULT_FIELD_BOUND),
        }
    }
}

pub const DEFAULT_FIELD_BOUND: u128 = (1u128 << 63) - 1;

fn parse_bound(v: &Option<Value>) -> Option<u128> {
    let raw = v.as_ref()?;
    match raw {
        Value::Number(n) => n.as_u64().map(|x| x as u128),
        Value::String(s) => s.parse::<u128>().ok(),
        _ => None,
    }
}

pub fn load_schema(path: &Path) -> anyhow::Result<InputSchema> {
    let content =
        std::fs::read_to_string(path).with_context(|| format!("read schema {}", path.display()))?;
    let schema: InputSchema = serde_json::from_str(&content)
        .with_context(|| format!("parse schema {}", path.display()))?;
    if schema.fields.is_empty() {
        return Err(anyhow!("schema has no fields: {}", path.display()));
    }
    Ok(schema)
}

pub fn schema_from_input_names(names: &[String]) -> InputSchema {
    let mut fields = Vec::with_capacity(names.len());
    for name in names {
        let field_type = if name.eq_ignore_ascii_case("flag") || name.eq_ignore_ascii_case("s") {
            "bool"
        } else {
            "u64"
        };
        fields.push(InputField {
            name: name.clone(),
            field_type: field_type.to_string(),
            min: Some(Value::String("0".to_string())),
            max: Some(Value::String("1000".to_string())),
        });
    }
    InputSchema { fields }
}
