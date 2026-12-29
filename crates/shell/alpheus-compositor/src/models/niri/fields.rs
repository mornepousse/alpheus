//! The readers of an event body's fields, each with the error that names what is missing.

use serde_json::Value;

pub(super) fn field_u64(body: &Value, key: &str) -> Result<u64, String> {
    body.get(key).and_then(Value::as_u64).ok_or_else(|| format!("field \"{key}\" missing"))
}

pub(super) fn field_bool(body: &Value, key: &str) -> Result<bool, String> {
    body.get(key).and_then(Value::as_bool).ok_or_else(|| format!("field \"{key}\" missing"))
}

pub(super) fn read<T: serde::de::DeserializeOwned>(name: &str, v: Option<&Value>) -> Result<T, String> {
    serde_json::from_value(v.cloned().unwrap_or(Value::Null)).map_err(|e| format!("unreadable {name}: {e}"))
}
