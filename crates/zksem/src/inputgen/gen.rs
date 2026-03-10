use num_bigint::BigUint;
use rand::{rngs::StdRng, Rng, SeedableRng};
use serde_json::{Map, Value};

use crate::inputgen::schema::{FieldKind, InputField, InputSchema};

pub fn gen_input(seed: u64, test_index: u64, schema: &InputSchema) -> Value {
    let mixed = seed ^ test_index.rotate_left(13) ^ 0x9E37_79B9_7F4A_7C15u64;
    let mut rng = StdRng::seed_from_u64(mixed);
    let mut obj = Map::new();

    for field in &schema.fields {
        let v = gen_value_for_field(&mut rng, field);
        obj.insert(field.name.clone(), Value::String(v));
    }

    Value::Object(obj)
}

fn gen_value_for_field(rng: &mut StdRng, field: &InputField) -> String {
    let min = field.min_u128();
    let max = field.max_u128().max(min);

    match field.kind() {
        FieldKind::Bool => {
            let roll = rng.gen_range(0..100);
            let v = match roll {
                0..=44 => 0,
                45..=89 => 1,
                _ => 2,
            };
            v.to_string()
        }
        FieldKind::FieldElement => {
            let roll = rng.gen_range(0..100);
            if roll < 45 {
                return random_in_range(rng, min, max).to_string();
            }
            field_element_edges(rng)
        }
        _ => {
            let roll = rng.gen_range(0..100);
            if roll < 40 {
                return random_in_range(rng, min, max).to_string();
            }

            let edge_pool = edge_candidates(min, max);
            edge_pool[rng.gen_range(0..edge_pool.len())].to_string()
        }
    }
}

fn edge_candidates(min: u128, max: u128) -> Vec<u128> {
    let mut v = vec![min, max, 0, 1, 2, 3, 5, 7, 10, 16, 31, 63, 127, 255];

    if max > 0 {
        v.push(max - 1);
    }
    if max < u128::MAX {
        v.push(max + 1);
    }
    if min < max {
        v.push(min.saturating_add(1));
    }

    v.push((1u128 << 16) - 1);
    v.push((1u128 << 32) - 1);
    v.push((1u128 << 40) - 1);
    v.push((1u128 << 63) - 1);
    v.push((1u128 << 64) - 1);
    v.push((1u128 << 96) - 1);
    v.push((1u128 << 127) - 1);
    v.push(u128::MAX);

    v.into_iter().filter(|x| *x >= min).collect()
}

fn random_in_range(rng: &mut StdRng, min: u128, max: u128) -> u128 {
    if min >= max {
        return min;
    }
    let width = max - min;
    min + (rng.gen::<u128>() % (width + 1))
}

fn field_element_edges(rng: &mut StdRng) -> String {
    let Some(p) = BigUint::parse_bytes(
        b"21888242871839275222246405745257275088548364400416034343698204186575808495617",
        10,
    ) else {
        return "0".to_string();
    };
    let two_32 = BigUint::from(1u8) << 32usize;
    let two_252 = BigUint::from(1u8) << 252usize;

    let pool = vec![
        BigUint::from(0u8),
        BigUint::from(1u8),
        BigUint::from(2u8),
        &two_32 - BigUint::from(1u8),
        two_32.clone(),
        &two_32 + BigUint::from(1u8),
        &two_252 - BigUint::from(1u8),
        two_252.clone(),
        &two_252 + BigUint::from(1u8),
        &p - BigUint::from(1u8),
        p.clone(),
        &p + BigUint::from(1u8),
    ];
    pool[rng.gen_range(0..pool.len())].to_str_radix(10)
}
