//! Rust. Document canonique et keccak256 utilisés pour l'ancrage et la vérification.
//! C'est l'unique calcul de hash de production. Le paquet TypeScript `packages/canonical`
//! ne sert pas au worker.

use tiny_keccak::{Hasher, Keccak};

/// Empreinte `0x` + hex de keccak256 sur les octets UTF-8 du JSON canonique.
pub fn analysis_hash(value: &serde_json::Value) -> String {
    let bytes = canonicalize(value).into_bytes();
    let mut hasher = Keccak::v256();
    hasher.update(&bytes);
    let mut out = [0u8; 32];
    hasher.finalize(&mut out);
    format!("0x{}", hex_encode(&out))
}

pub fn canonicalize(value: &serde_json::Value) -> String {
    serde_json::to_string(&sort_value(value)).expect("valeur JSON sérialisable")
}

fn sort_value(value: &serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Object(map) => {
            let mut keys: Vec<_> = map.keys().cloned().collect();
            keys.sort();
            let mut sorted = serde_json::Map::new();
            for key in keys {
                if let Some(child) = map.get(&key) {
                    sorted.insert(key, sort_value(child));
                }
            }
            serde_json::Value::Object(sorted)
        }
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.iter().map(sort_value).collect())
        }
        other => other.clone(),
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}
