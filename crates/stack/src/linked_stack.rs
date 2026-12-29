//! Native LIFO stack with:
//! - Contiguous `Vec<f64>` fast path (8 B/elem) for numeric stacks.
//! - Automatic seamless promotion to `Vec<StoredValue>` (24 B/elem) for mixed
//!   or non-numeric stacks.
//! - O(1) push, pop, and peek. Iteration and `toArray` yield top-to-bottom.

use napi::bindgen_prelude::Unknown;
use napi::{sys, Env, JsValue, Result};
use napi_derive::napi;
use ts_collections_core::StoredValue;

enum Backing {
    Numbers(Vec<f64>),
    Generic(Vec<StoredValue>),
}

#[inline]
fn try_read_f64(env: sys::napi_env, raw: sys::napi_value) -> Option<f64> {
    let mut vtype = sys::ValueType::napi_undefined;
    if unsafe { sys::napi_typeof(env, raw, &mut vtype) } != sys::Status::napi_ok {
        return None;
    }
    if vtype != sys::ValueType::napi_number {
        return None;
    }
    let mut num = 0.0f64;
    if unsafe { sys::napi_get_value_double(env, raw, &mut num) } != sys::Status::napi_ok {
        return None;
    }
    Some(num)
}

#[inline]
fn create_js_number<'env>(env: &'env Env, value: f64) -> Result<Unknown<'env>> {
    let mut out: sys::napi_value = std::ptr::null_mut();
    let status = unsafe { sys::napi_create_double(env.raw(), value, &mut out) };
    if status != sys::Status::napi_ok {
        return Err(napi::Error::from_status(napi::Status::from(status)));
    }
    Ok(unsafe { Unknown::from_raw_unchecked(env.raw(), out) })
}

#[napi]
pub struct NativeLinkedStack {
    backing: Backing,
}

impl Default for NativeLinkedStack {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeLinkedStack {
    fn promote_to_generic(&mut self) -> &mut Vec<StoredValue> {
        if let Backing::Numbers(ref mut nums) = self.backing {
            let mut gen = Vec::with_capacity(nums.len());
            for n in nums.drain(..) {
                gen.push(StoredValue::Number(n));
            }
            self.backing = Backing::Generic(gen);
        }
        match self.backing {
            Backing::Generic(ref mut g) => g,
            Backing::Numbers(_) => unreachable!(),
        }
    }
}

#[napi]
impl NativeLinkedStack {
    #[napi(constructor)]
    pub fn new() -> Self {
        Self {
            backing: Backing::Numbers(Vec::new()),
        }
    }

    #[napi]
    pub fn push(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        if let Backing::Numbers(ref mut nums) = self.backing {
            if let Some(n) = try_read_f64(env.raw(), element.raw()) {
                nums.push(n);
                return Ok(true);
            }
            let val = StoredValue::from_unknown(&env, &element)?;
            self.promote_to_generic().push(val);
            return Ok(true);
        }
        let val = StoredValue::from_unknown(&env, &element)?;
        if let Backing::Generic(ref mut g) = self.backing {
            g.push(val);
        }
        Ok(true)
    }

    #[napi]
    pub fn pop<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        match &mut self.backing {
            Backing::Numbers(nums) => match nums.pop() {
                Some(n) => create_js_number(env, n),
                None => StoredValue::Undefined.to_unknown(env),
            },
            Backing::Generic(gen) => match gen.pop() {
                Some(v) => v.to_unknown(env),
                None => StoredValue::Undefined.to_unknown(env),
            },
        }
    }

    #[napi]
    pub fn peek<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        match &self.backing {
            Backing::Numbers(nums) => match nums.last() {
                Some(&n) => create_js_number(env, n),
                None => StoredValue::Undefined.to_unknown(env),
            },
            Backing::Generic(gen) => match gen.last() {
                Some(v) => v.to_unknown(env),
                None => StoredValue::Undefined.to_unknown(env),
            },
        }
    }

    #[napi]
    pub fn size(&self) -> u32 {
        match &self.backing {
            Backing::Numbers(n) => n.len() as u32,
            Backing::Generic(g) => g.len() as u32,
        }
    }

    #[napi(js_name = "isEmpty")]
    pub fn is_empty(&self) -> bool {
        match &self.backing {
            Backing::Numbers(n) => n.is_empty(),
            Backing::Generic(g) => g.is_empty(),
        }
    }

    #[napi]
    pub fn clear(&mut self) {
        self.backing = Backing::Numbers(Vec::new());
    }

    #[napi]
    pub fn contains(&self, env: Env, element: Unknown<'_>) -> Result<bool> {
        match &self.backing {
            Backing::Numbers(nums) => {
                let Some(target) = try_read_f64(env.raw(), element.raw()) else {
                    return Ok(false);
                };
                Ok(nums.iter().rev().any(|&n| n == target))
            }
            Backing::Generic(gen) => {
                let raw_env = env.raw();
                let raw_target = element.raw();
                for item in gen.iter().rev() {
                    if item.strict_equals_raw(raw_env, raw_target)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
        }
    }

    #[napi]
    pub fn remove(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        match &mut self.backing {
            Backing::Numbers(nums) => {
                let Some(target) = try_read_f64(env.raw(), element.raw()) else {
                    return Ok(false);
                };
                for idx in (0..nums.len()).rev() {
                    if nums[idx] == target {
                        nums.remove(idx);
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Backing::Generic(gen) => {
                let raw_env = env.raw();
                let raw_target = element.raw();
                for idx in (0..gen.len()).rev() {
                    if gen[idx].strict_equals_raw(raw_env, raw_target)? {
                        gen.remove(idx);
                        return Ok(true);
                    }
                }
                Ok(false)
            }
        }
    }

    #[napi(js_name = "toArray")]
    pub fn to_array<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        match &self.backing {
            Backing::Numbers(nums) => {
                let mut out = Vec::with_capacity(nums.len());
                for &n in nums.iter().rev() {
                    out.push(create_js_number(env, n)?);
                }
                Ok(out)
            }
            Backing::Generic(gen) => {
                let mut out = Vec::with_capacity(gen.len());
                for item in gen.iter().rev() {
                    out.push(item.to_unknown(env)?);
                }
                Ok(out)
            }
        }
    }
}
