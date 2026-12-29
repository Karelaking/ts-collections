//! Native LIFO stack backed by a contiguous Rust `Vec<StoredValue>` with O(1)
//! push, pop, and peek. Iteration and `toArray` yield elements top-to-bottom.

use napi::bindgen_prelude::Unknown;
use napi::{Env, Result};
use napi_derive::napi;
use ts_collections_core::StoredValue;

#[napi]
pub struct NativeLinkedStack {
    elements: Vec<StoredValue>,
}

impl Default for NativeLinkedStack {
    fn default() -> Self {
        Self::new()
    }
}

#[napi]
impl NativeLinkedStack {
    #[napi(constructor)]
    pub fn new() -> Self {
        Self {
            elements: Vec::new(),
        }
    }

    #[napi]
    pub fn push(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        self.elements.push(StoredValue::from_unknown(&env, &element)?);
        Ok(true)
    }

    #[napi]
    pub fn pop<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.elements.pop() {
            Some(v) => v.to_unknown(env),
            None => StoredValue::Undefined.to_unknown(env),
        }
    }

    #[napi]
    pub fn peek<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.elements.last() {
            Some(v) => v.to_unknown(env),
            None => StoredValue::Undefined.to_unknown(env),
        }
    }

    #[napi]
    pub fn size(&self) -> u32 {
        self.elements.len() as u32
    }

    #[napi(js_name = "isEmpty")]
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    #[napi]
    pub fn clear(&mut self) {
        self.elements.clear();
    }

    #[napi]
    pub fn contains(&self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let target = StoredValue::from_unknown(&env, &element)?;
        let raw_env = env.raw();
        for item in self.elements.iter().rev() {
            if item.strict_equals(raw_env, &target)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    #[napi]
    pub fn remove(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let target = StoredValue::from_unknown(&env, &element)?;
        let raw_env = env.raw();
        for idx in (0..self.elements.len()).rev() {
            if self.elements[idx].strict_equals(raw_env, &target)? {
                self.elements.remove(idx);
                return Ok(true);
            }
        }
        Ok(false)
    }

    #[napi(js_name = "toArray")]
    pub fn to_array<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        let mut out = Vec::with_capacity(self.elements.len());
        for item in self.elements.iter().rev() {
            out.push(item.to_unknown(env)?);
        }
        Ok(out)
    }
}
