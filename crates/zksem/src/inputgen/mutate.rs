use num_bigint::BigUint;
use rand::{rngs::StdRng, Rng, SeedableRng};
use serde_json::{Map, Value};

const WRAP_RISK_VALUES: [&str; 4] = [
    "18446744073709551616",
    "340282366920938463463374607431768211455",
    "21888242871839275222246405745257275088548364400416034343698204186575808495616",
    "21888242871839275222246405745257275088548364400416034343698204186575808495617",
];
const NEGATIVE_EDGE_VALUES: [&str; 4] = ["-1", "-2", "-4294967296", "-18446744073709551616"];
const BN254_FIELD_MODULUS: &str =
    "21888242871839275222246405745257275088548364400416034343698204186575808495617";

pub fn mutate_input(seed: u64, test_index: u64, base: &Value) -> Value {
    let mixed = seed ^ test_index.rotate_left(17) ^ 0xA24B_AED4_963E_E407u64;
    let mut rng = StdRng::seed_from_u64(mixed);

    let mut obj = match base {
        Value::Object(m) => m.clone(),
        _ => return base.clone(),
    };

    let mut keys: Vec<String> = obj.keys().cloned().collect();
    keys.sort();
    if keys.is_empty() {
        return Value::Object(obj);
    }

    let op_count = 1
        + (rng.gen_range(0..100) >= 55) as usize
        + (rng.gen_range(0..100) >= 80) as usize
        + (rng.gen_range(0..100) >= 94) as usize;
    for _ in 0..op_count {
        let op = rng.gen_range(0..14);
        match op {
            0 => zero_field(&mut rng, &mut obj, &keys),
            1 => set_boundary_field(&mut rng, &mut obj, &keys),
            2 => swap_fields(&mut rng, &mut obj, &keys),
            3 => add_sub_delta(&mut rng, &mut obj, &keys),
            4 => set_wrap_risk(&mut rng, &mut obj, &keys),
            5 => copy_field_value(&mut rng, &mut obj, &keys),
            6 => bitflip_low_bits(&mut rng, &mut obj, &keys),
            7 => set_power_of_two_boundary(&mut rng, &mut obj, &keys),
            8 => set_negative_edge(&mut rng, &mut obj, &keys),
            9 => toggle_boolean_like(&mut rng, &mut obj, &keys),
            10 => paired_index_wrap_mutation(&mut rng, &mut obj, &keys),
            11 => set_field_modulus_boundary(&mut rng, &mut obj, &keys),
            12 => set_bitlength_jump_boundary(&mut rng, &mut obj, &keys),
            _ => relation_guided_mutation(&mut rng, &mut obj),
        }
    }

    Value::Object(obj)
}

fn zero_field(rng: &mut StdRng, obj: &mut Map<String, Value>, keys: &[String]) {
    let k = &keys[rng.gen_range(0..keys.len())];
    obj.insert(k.clone(), Value::String("0".to_string()));
}

fn set_boundary_field(rng: &mut StdRng, obj: &mut Map<String, Value>, keys: &[String]) {
    let k = &keys[rng.gen_range(0..keys.len())];
    let candidates = [
        "1",
        "2",
        "255",
        "65535",
        "4294967295",
        "18446744073709551615",
        "18446744073709551616",
        "340282366920938463463374607431768211455",
    ];
    obj.insert(
        k.clone(),
        Value::String(candidates[rng.gen_range(0..candidates.len())].to_string()),
    );
}

fn swap_fields(rng: &mut StdRng, obj: &mut Map<String, Value>, keys: &[String]) {
    if keys.len() < 2 {
        return;
    }
    let i = rng.gen_range(0..keys.len());
    let mut j = rng.gen_range(0..keys.len());
    if i == j {
        j = (j + 1) % keys.len();
    }

    let ki = &keys[i];
    let kj = &keys[j];
    let vi = obj.get(ki).cloned();
    let vj = obj.get(kj).cloned();
    if let (Some(a), Some(b)) = (vi, vj) {
        obj.insert(ki.clone(), b);
        obj.insert(kj.clone(), a);
    }
}

fn add_sub_delta(rng: &mut StdRng, obj: &mut Map<String, Value>, keys: &[String]) {
    let k = &keys[rng.gen_range(0..keys.len())];
    let cur = obj
        .get(k)
        .and_then(value_as_biguint)
        .unwrap_or_else(|| BigUint::from(rng.gen_range(0..1000u64)));

    let delta = BigUint::from([1u64, 2, 3, 7, 31, 127, 1024, 65535][rng.gen_range(0..8)]);
    let next = if rng.gen_bool(0.5) {
        &cur + &delta
    } else if cur > delta {
        &cur - &delta
    } else {
        BigUint::from(0u8)
    };
    obj.insert(k.clone(), Value::String(next.to_str_radix(10)));
}

fn set_wrap_risk(rng: &mut StdRng, obj: &mut Map<String, Value>, keys: &[String]) {
    let k = &keys[rng.gen_range(0..keys.len())];
    obj.insert(
        k.clone(),
        Value::String(WRAP_RISK_VALUES[rng.gen_range(0..WRAP_RISK_VALUES.len())].to_string()),
    );
}

fn copy_field_value(rng: &mut StdRng, obj: &mut Map<String, Value>, keys: &[String]) {
    if keys.len() < 2 {
        return;
    }
    let src_idx = rng.gen_range(0..keys.len());
    let mut dst_idx = rng.gen_range(0..keys.len());
    if src_idx == dst_idx {
        dst_idx = (dst_idx + 1) % keys.len();
    }

    let src = &keys[src_idx];
    let dst = &keys[dst_idx];
    if let Some(v) = obj.get(src).cloned() {
        obj.insert(dst.clone(), v);
    }
}

fn bitflip_low_bits(rng: &mut StdRng, obj: &mut Map<String, Value>, keys: &[String]) {
    let k = &keys[rng.gen_range(0..keys.len())];
    let cur = obj
        .get(k)
        .and_then(value_as_biguint)
        .unwrap_or_else(|| BigUint::from(rng.gen_range(0..4096u64)));
    let bit = rng.gen_range(0..16) as usize;
    let flipped = cur ^ (BigUint::from(1u8) << bit);
    obj.insert(k.clone(), Value::String(flipped.to_str_radix(10)));
}

fn set_power_of_two_boundary(rng: &mut StdRng, obj: &mut Map<String, Value>, keys: &[String]) {
    let k = &keys[rng.gen_range(0..keys.len())];
    let n = [8u32, 16, 31, 32, 40, 63, 64, 80, 96, 127, 128][rng.gen_range(0..11)];
    let pow2 = BigUint::from(1u8) << (n as usize);
    let next = match rng.gen_range(0..3) {
        0 => &pow2 - BigUint::from(1u8),
        1 => pow2,
        _ => &pow2 + BigUint::from(1u8),
    };
    obj.insert(k.clone(), Value::String(next.to_str_radix(10)));
}

fn set_negative_edge(rng: &mut StdRng, obj: &mut Map<String, Value>, keys: &[String]) {
    let k = &keys[rng.gen_range(0..keys.len())];
    obj.insert(
        k.clone(),
        Value::String(
            NEGATIVE_EDGE_VALUES[rng.gen_range(0..NEGATIVE_EDGE_VALUES.len())].to_string(),
        ),
    );
}

fn toggle_boolean_like(rng: &mut StdRng, obj: &mut Map<String, Value>, keys: &[String]) {
    let candidates = keys
        .iter()
        .filter(|k| looks_boolean_like(k))
        .cloned()
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        return;
    }
    let k = &candidates[rng.gen_range(0..candidates.len())];
    let val = ["0", "1", "2", "3"][rng.gen_range(0..4)];
    obj.insert(k.clone(), Value::String(val.to_string()));
}

fn paired_index_wrap_mutation(rng: &mut StdRng, obj: &mut Map<String, Value>, keys: &[String]) {
    let candidates = keys
        .iter()
        .filter(|k| looks_index_like(k) || looks_nullifier_like(k))
        .cloned()
        .collect::<Vec<_>>();
    let target_key = if candidates.is_empty() {
        keys[rng.gen_range(0..keys.len())].clone()
    } else {
        candidates[rng.gen_range(0..candidates.len())].clone()
    };

    let base = obj
        .get(&target_key)
        .and_then(value_as_biguint)
        .unwrap_or_else(|| BigUint::from(rng.gen_range(0..(1u64 << 16))));
    let plus_2_32 = &base + (BigUint::from(1u8) << 32usize);
    obj.insert(target_key, Value::String(plus_2_32.to_str_radix(10)));
}

fn set_field_modulus_boundary(rng: &mut StdRng, obj: &mut Map<String, Value>, keys: &[String]) {
    let candidates = keys
        .iter()
        .filter(|k| looks_nullifier_like(k) || looks_range_sensitive(k))
        .cloned()
        .collect::<Vec<_>>();
    let target_key = if candidates.is_empty() {
        keys[rng.gen_range(0..keys.len())].clone()
    } else {
        candidates[rng.gen_range(0..candidates.len())].clone()
    };

    let Some(p) = BigUint::parse_bytes(BN254_FIELD_MODULUS.as_bytes(), 10) else {
        set_wrap_risk(rng, obj, keys);
        return;
    };
    let vals = [
        &p - BigUint::from(1u8),
        p.clone(),
        &p + BigUint::from(1u8),
        &p + BigUint::from(2u8),
        &p + (BigUint::from(1u8) << 32usize),
    ];
    let pick = vals[rng.gen_range(0..vals.len())].clone();
    obj.insert(target_key, Value::String(pick.to_str_radix(10)));
}

fn set_bitlength_jump_boundary(rng: &mut StdRng, obj: &mut Map<String, Value>, keys: &[String]) {
    let target_key = keys[rng.gen_range(0..keys.len())].clone();
    let n = [31u32, 32, 63, 64, 127, 128, 251, 252, 253, 254][rng.gen_range(0..10)];
    let pow2 = BigUint::from(1u8) << (n as usize);
    let value = match rng.gen_range(0..3) {
        0 => &pow2 - BigUint::from(1u8),
        1 => pow2,
        _ => &pow2 + BigUint::from(1u8),
    };
    obj.insert(target_key, Value::String(value.to_str_radix(10)));
}

fn relation_guided_mutation(rng: &mut StdRng, obj: &mut Map<String, Value>) {
    let a = get_num(obj, "a");
    let b = get_num(obj, "b");
    let c = get_num(obj, "c");

    if let (Some(aa), Some(bb), Some(_)) = (a, b, c) {
        let exact = &aa * &bb;
        let next = if rng.gen_bool(0.5) {
            exact
        } else if rng.gen_bool(0.5) {
            &exact + BigUint::from(1u8)
        } else if exact > BigUint::from(0u8) {
            &exact - BigUint::from(1u8)
        } else {
            exact
        };
        obj.insert("c".to_string(), Value::String(next.to_str_radix(10)));
    }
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

fn looks_index_like(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("idx")
        || n.contains("index")
        || n.contains("note_index")
        || n.contains("commitment_index")
}

fn looks_nullifier_like(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("nullifier")
}

fn looks_range_sensitive(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with("id")
        || n.contains("group")
        || n.contains("leaf")
        || n.contains("root")
        || n.contains("amount")
        || n.contains("balance")
        || n.contains("value")
}

fn get_num(obj: &Map<String, Value>, key: &str) -> Option<BigUint> {
    obj.get(key).and_then(value_as_biguint)
}

fn value_as_biguint(v: &Value) -> Option<BigUint> {
    match v {
        Value::Number(n) => n.as_u64().map(BigUint::from),
        Value::String(s) => BigUint::parse_bytes(s.as_bytes(), 10),
        _ => None,
    }
}
