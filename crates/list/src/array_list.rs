//! Native `ArrayList` storage backed by a contiguous Rust `Vec<StoredValue>`.

use napi::bindgen_prelude::Unknown;
use napi::{Env, Result};
use napi_derive::napi;
use ts_collections_core::{
    collection_empty_error, index_out_of_bounds_error, invalid_index_range_error, StoredValue,
};

#[napi]
pub struct NativeArrayList {
    elements: Vec<StoredValue>,
}

impl Default for NativeArrayList {
    fn default() -> Self {
        Self::new()
    }
}

#[napi]
impl NativeArrayList {
    #[napi(constructor)]
    pub fn new() -> Self {
        Self {
            elements: Vec::new(),
        }
    }

    #[napi]
    pub fn add(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        self.elements.push(StoredValue::from_unknown(&env, &element)?);
        Ok(true)
    }

    #[napi(js_name = "addFirst")]
    pub fn add_first(&mut self, env: Env, element: Unknown<'_>) -> Result<()> {
        self.elements
            .insert(0, StoredValue::from_unknown(&env, &element)?);
        Ok(())
    }

    #[napi(js_name = "addLast")]
    pub fn add_last(&mut self, env: Env, element: Unknown<'_>) -> Result<()> {
        self.elements.push(StoredValue::from_unknown(&env, &element)?);
        Ok(())
    }

    #[napi(js_name = "addAt")]
    pub fn add_at(&mut self, env: Env, index: i64, element: Unknown<'_>) -> Result<()> {
        let idx = self.check_insert_index(index)?;
        self.elements
            .insert(idx, StoredValue::from_unknown(&env, &element)?);
        Ok(())
    }

    #[napi]
    pub fn get<'env>(&self, env: &'env Env, index: i64) -> Result<Unknown<'env>> {
        let idx = self.check_index(index)?;
        self.elements[idx].to_unknown(env)
    }

    #[napi(js_name = "getFirst")]
    pub fn get_first<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.elements.first() {
            Some(val) => val.to_unknown(env),
            None => Err(collection_empty_error("List is empty")),
        }
    }

    #[napi(js_name = "getLast")]
    pub fn get_last<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.elements.last() {
            Some(val) => val.to_unknown(env),
            None => Err(collection_empty_error("List is empty")),
        }
    }

    #[napi]
    pub fn set<'env>(
        &mut self,
        env: &'env Env,
        index: i64,
        element: Unknown<'_>,
    ) -> Result<Unknown<'env>> {
        let idx = self.check_index(index)?;
        let new_val = StoredValue::from_unknown(env, &element)?;
        let old_val = std::mem::replace(&mut self.elements[idx], new_val);
        old_val.to_unknown(env)
    }

    #[napi]
    pub fn remove(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let idx = self.find_first_strict(&env, &element)?;
        if let Some(i) = idx {
            self.elements.remove(i);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    #[napi(js_name = "removeAt")]
    pub fn remove_at<'env>(&mut self, env: &'env Env, index: i64) -> Result<Unknown<'env>> {
        let idx = self.check_index(index)?;
        let removed = self.elements.remove(idx);
        removed.to_unknown(env)
    }

    #[napi(js_name = "removeFirst")]
    pub fn remove_first<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        if self.elements.is_empty() {
            return Err(collection_empty_error("List is empty"));
        }
        let removed = self.elements.remove(0);
        removed.to_unknown(env)
    }

    #[napi(js_name = "removeLast")]
    pub fn remove_last<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.elements.pop() {
            Some(val) => val.to_unknown(env),
            None => Err(collection_empty_error("List is empty")),
        }
    }

    #[napi(js_name = "indexOf")]
    pub fn index_of(&self, env: Env, element: Unknown<'_>) -> Result<i64> {
        Ok(match self.find_first_strict(&env, &element)? {
            Some(i) => i as i64,
            None => -1,
        })
    }

    #[napi(js_name = "lastIndexOf")]
    pub fn last_index_of(&self, env: Env, element: Unknown<'_>) -> Result<i64> {
        let target = StoredValue::from_unknown(&env, &element)?;
        let raw_env = env.raw();
        for (i, item) in self.elements.iter().enumerate().rev() {
            if item.strict_equals(raw_env, &target)? {
                return Ok(i as i64);
            }
        }
        Ok(-1)
    }

    #[napi]
    pub fn contains(&self, env: Env, element: Unknown<'_>) -> Result<bool> {
        // Matches Array.prototype.includes (SameValueZero).
        let target = StoredValue::from_unknown(&env, &element)?;
        let raw_env = env.raw();
        for item in &self.elements {
            if item.same_value_zero(raw_env, &target)? {
                return Ok(true);
            }
        }
        Ok(false)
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
    pub fn slice<'env>(
        &self,
        env: &'env Env,
        from_index: i64,
        to_index: i64,
    ) -> Result<Vec<Unknown<'env>>> {
        let len = self.elements.len() as i64;
        if from_index < 0 || to_index > len || from_index > to_index {
            return Err(invalid_index_range_error());
        }
        let mut out = Vec::with_capacity((to_index - from_index) as usize);
        for item in &self.elements[from_index as usize..to_index as usize] {
            out.push(item.to_unknown(env)?);
        }
        Ok(out)
    }

    #[napi(js_name = "toArray")]
    pub fn to_array<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        let mut out = Vec::with_capacity(self.elements.len());
        for item in &self.elements {
            out.push(item.to_unknown(env)?);
        }
        Ok(out)
    }

    fn find_first_strict(&self, env: &Env, element: &Unknown<'_>) -> Result<Option<usize>> {
        let target = StoredValue::from_unknown(env, element)?;
        let raw_env = env.raw();
        for (i, item) in self.elements.iter().enumerate() {
            if item.strict_equals(raw_env, &target)? {
                return Ok(Some(i));
            }
        }
        Ok(None)
    }

    fn check_index(&self, index: i64) -> Result<usize> {
        if index < 0 || index >= self.elements.len() as i64 {
            return Err(index_out_of_bounds_error(index));
        }
        Ok(index as usize)
    }

    fn check_insert_index(&self, index: i64) -> Result<usize> {
        if index < 0 || index > self.elements.len() as i64 {
            return Err(index_out_of_bounds_error(index));
        }
        Ok(index as usize)
    }
}
