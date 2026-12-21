use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::{Map, Value};

const DEFAULT_JSON: &str = include_str!("../../resources/lang/default.json");
const EN_JSON: &str = include_str!("../../resources/lang/en.json");
const AR_JSON: &str = include_str!("../../resources/lang/ar.json");
const FA_JSON: &str = include_str!("../../resources/lang/fa.json");

fn parse(raw: &str) -> HashMap<String, String> {
    serde_json::from_str::<HashMap<String, String>>(raw).unwrap_or_default()
}

fn default_map() -> &'static HashMap<String, String> {
    static MAP: OnceLock<HashMap<String, String>> = OnceLock::new();
    MAP.get_or_init(|| parse(DEFAULT_JSON))
}

fn locale_map(code: &str) -> Option<&'static HashMap<String, String>> {
    static EN: OnceLock<HashMap<String, String>> = OnceLock::new();
    static AR: OnceLock<HashMap<String, String>> = OnceLock::new();
    static FA: OnceLock<HashMap<String, String>> = OnceLock::new();
    match code {
        "en" => Some(EN.get_or_init(|| parse(EN_JSON))),
        "ar" => Some(AR.get_or_init(|| parse(AR_JSON))),
        "fa" => Some(FA.get_or_init(|| parse(FA_JSON))),
        _ => None,
    }
}

/// Mirror of `__($key)`: locale file first, then default.json, then the key itself.
pub fn trans(code: &str, key: &str) -> String {
    if let Some(map) = locale_map(code) {
        if let Some(v) = map.get(key) {
            return v.clone();
        }
    }
    if let Some(v) = default_map().get(key) {
        return v.clone();
    }
    key.to_string()
}

/// Mirror of FrontApiController::translations(): `{lang}.json + default.json`.
pub fn translations(code: &str) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(map) = locale_map(code) {
        for (k, v) in map {
            out.insert(k.clone(), Value::String(v.clone()));
        }
    }
    for (k, v) in default_map() {
        out.entry(k.clone()).or_insert_with(|| Value::String(v.clone()));
    }
    out
}
