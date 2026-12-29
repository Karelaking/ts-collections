//! Comparison semantics matching `src/utils/comparison.ts` verbatim.

use std::cmp::Ordering;
use std::ptr;

use napi::{sys, Error, Result, Status};

use crate::error::comparator_required_error;
use crate::value::StoredValue;

fn compare_nullish(a: &StoredValue, b: &StoredValue) -> Option<f64> {
    match (a, b) {
        (StoredValue::Null, StoredValue::Null) => Some(0.0),
        (StoredValue::Null, _) => Some(-1.0),
        (_, StoredValue::Null) => Some(1.0),
        (StoredValue::Undefined, StoredValue::Undefined) => Some(0.0),
        (StoredValue::Undefined, _) => Some(-1.0),
        (_, StoredValue::Undefined) => Some(1.0),
        _ => None,
    }
}

/// Compares two stored JS values using the exact default rules from
/// `src/utils/comparison.ts`:
/// - `null` < `undefined` < other values
/// - `number`: `a - b`
/// - `string`: UTF-16 code unit lexicographical order
/// - `bigint`: exact mathematical order
/// - `boolean`: `Number(a) - Number(b)`
/// - `Date`: `a.getTime() - b.getTime()`
/// - anything else: throws `ComparatorRequiredError` message
pub fn compare_comparable_values(
    env: sys::napi_env,
    a: &StoredValue,
    b: &StoredValue,
    subject: &str,
) -> Result<f64> {
    if let Some(cmp) = compare_nullish(a, b) {
        return Ok(cmp);
    }

    match (a, b) {
        (StoredValue::Number(x), StoredValue::Number(y)) => Ok(x - y),
        (StoredValue::String(x), StoredValue::String(y)) => Ok(match x.cmp(y) {
            Ordering::Less => -1.0,
            Ordering::Equal => 0.0,
            Ordering::Greater => 1.0,
        }),
        (StoredValue::BigInt(x), StoredValue::BigInt(y)) => Ok(match x.cmp(y) {
            Ordering::Less => -1.0,
            Ordering::Equal => 0.0,
            Ordering::Greater => 1.0,
        }),
        (StoredValue::Boolean(x), StoredValue::Boolean(y)) => {
            Ok((i32::from(*x) - i32::from(*y)) as f64)
        }
        (StoredValue::Ref(_), StoredValue::Ref(_)) => {
            if let (Some(ta), Some(tb)) = (a.as_date_time(env)?, b.as_date_time(env)?) {
                Ok(ta - tb)
            } else {
                Err(comparator_required_error(subject))
            }
        }
        _ => Err(comparator_required_error(subject)),
    }
}

/// Calls either a user-supplied JS comparator function or falls back to
/// `compare_comparable_values`.
pub fn compare_with_optional_comparator(
    env: sys::napi_env,
    comparator: Option<&StoredValue>,
    a: &StoredValue,
    b: &StoredValue,
    subject: &str,
) -> Result<f64> {
    let Some(cmp_val) = comparator else {
        return compare_comparable_values(env, a, b, subject);
    };

    let cmp_fn = cmp_val.to_raw(env)?;
    let raw_a = a.to_raw(env)?;
    let raw_b = b.to_raw(env)?;
    let args = [raw_a, raw_b];

    let mut undefined: sys::napi_value = ptr::null_mut();
    let status = unsafe { sys::napi_get_undefined(env, &mut undefined) };
    if status != sys::Status::napi_ok {
        return Err(Error::new(
            Status::from(status),
            "Failed to get undefined for comparator call",
        ));
    }

    let mut result: sys::napi_value = ptr::null_mut();
    let status =
        unsafe { sys::napi_call_function(env, undefined, cmp_fn, 2, args.as_ptr(), &mut result) };
    if status != sys::Status::napi_ok {
        let mut is_pending = false;
        unsafe {
            let _ = sys::napi_is_exception_pending(env, &mut is_pending);
        }
        if is_pending {
            return Err(Error::from_status(Status::PendingException));
        }
        return Err(Error::new(
            Status::GenericFailure,
            "Comparator threw an error",
        ));
    }

    let mut out = 0.0f64;
    let status = unsafe { sys::napi_get_value_double(env, result, &mut out) };
    if status != sys::Status::napi_ok {
        return Err(Error::new(
            Status::InvalidArg,
            "Comparator must return a number",
        ));
    }
    Ok(out)
}
