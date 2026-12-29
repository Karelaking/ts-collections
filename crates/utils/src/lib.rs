//! Modular NAPI-RS utilities addon providing native comparison, runtime type
//! detection, and zero-regex sensitive-key redaction checks.

use napi::bindgen_prelude::Unknown;
use napi::{Env, JsValue, Result};
use napi_derive::napi;
use ts_collections_core::{compare_comparable_values as core_compare, StoredValue};

const SENSITIVE_SUBSTRINGS: [&[u8]; 5] = [
    b"password",
    b"secret",
    b"token",
    b"credential",
    b"key",
];

/// Compares two comparable JS values (`null`, `undefined`, `number`, `string`,
/// `bigint`, `boolean`, `Date`). Throws with the `COMPARATOR_REQUIRED` message
/// for non-primitive or mismatched types.
#[napi(js_name = "compareComparableValues")]
pub fn compare_comparable_values(
    env: Env,
    a: Unknown<'_>,
    b: Unknown<'_>,
    subject: Option<String>,
) -> Result<f64> {
    let va = StoredValue::from_unknown(&env, &a)?;
    let vb = StoredValue::from_unknown(&env, &b)?;
    core_compare(env.raw(), &va, &vb, subject.as_deref().unwrap_or("element"))
}

/// Returns the runtime JS type string (`null`, `undefined`, `array`, `number`,
/// `string`, `boolean`, `bigint`, `symbol`, `object`, or `function`).
#[napi(js_name = "describeType")]
pub fn describe_type(env: Env, value: Unknown<'_>) -> Result<String> {
    Ok(StoredValue::type_string(env.raw(), value.raw())?.to_owned())
}

/// Zero-regex ASCII case-insensitive check matching
/// `/password|secret|token|credential|key/i`.
#[napi(js_name = "isSensitiveKey")]
pub fn is_sensitive_key(key: String) -> bool {
    let haystack = key.as_bytes();
    for needle in SENSITIVE_SUBSTRINGS {
        if contains_ascii_case_insensitive(haystack, needle) {
            return true;
        }
    }
    false
}

#[inline]
fn contains_ascii_case_insensitive(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.len() > haystack.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle))
}
