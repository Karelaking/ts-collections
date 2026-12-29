//! Native `ArrayList` storage with:
//! - Contiguous `VecDeque<f64>` fast path (8 B/elem, 8 numbers per 64B cache line)
//!   for homogeneous numeric lists.
//! - Automatic seamless promotion to `VecDeque<StoredValue>` (24 B/elem) if a
//!   non-number element is inserted.
//! - O(1) `addFirst`/`addLast`/`removeFirst`/`removeLast` and O(1) indexed access.

use std::collections::VecDeque;

use napi::bindgen_prelude::Unknown;
use napi::{sys, Env, JsValue, Result};
use napi_derive::napi;
use ts_collections_core::{
    collection_empty_error, index_out_of_bounds_error, invalid_index_range_error, StoredValue,
};

enum Backing {
    Numbers(VecDeque<f64>),
    Generic(VecDeque<StoredValue>),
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
pub struct NativeArrayList {
    backing: Backing,
}

impl Default for NativeArrayList {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeArrayList {
    fn promote_to_generic(&mut self) -> &mut VecDeque<StoredValue> {
        if let Backing::Numbers(ref mut nums) = self.backing {
            let mut gen = VecDeque::with_capacity(nums.len());
            for n in nums.drain(..) {
                gen.push_back(StoredValue::Number(n));
            }
            self.backing = Backing::Generic(gen);
        }
        match self.backing {
            Backing::Generic(ref mut g) => g,
            Backing::Numbers(_) => unreachable!(),
        }
    }

    #[inline]
    fn len(&self) -> usize {
        match &self.backing {
            Backing::Numbers(n) => n.len(),
            Backing::Generic(g) => g.len(),
        }
    }

    #[inline]
    fn check_index(&self, index: i64) -> Result<usize> {
        if index < 0 || index >= self.len() as i64 {
            return Err(index_out_of_bounds_error(index));
        }
        Ok(index as usize)
    }

    #[inline]
    fn check_insert_index(&self, index: i64) -> Result<usize> {
        if index < 0 || index > self.len() as i64 {
            return Err(index_out_of_bounds_error(index));
        }
        Ok(index as usize)
    }
}

#[napi]
impl NativeArrayList {
    #[napi(constructor)]
    pub fn new() -> Self {
        Self {
            backing: Backing::Numbers(VecDeque::new()),
        }
    }

    #[napi]
    pub fn add(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        if let Backing::Numbers(ref mut nums) = self.backing {
            if let Some(n) = try_read_f64(env.raw(), element.raw()) {
                nums.push_back(n);
                return Ok(true);
            }
            let val = StoredValue::from_unknown(&env, &element)?;
            self.promote_to_generic().push_back(val);
            return Ok(true);
        }
        let val = StoredValue::from_unknown(&env, &element)?;
        if let Backing::Generic(ref mut g) = self.backing {
            g.push_back(val);
        }
        Ok(true)
    }

    #[napi(js_name = "addBatch")]
    pub fn add_batch(&mut self, env: Env, elements: Vec<Unknown<'_>>) -> Result<bool> {
        if elements.is_empty() {
            return Ok(false);
        }
        let raw_env = env.raw();
        let mut idx = 0;
        if let Backing::Numbers(ref mut nums) = self.backing {
            nums.reserve(elements.len());
            while idx < elements.len() {
                if let Some(n) = try_read_f64(raw_env, elements[idx].raw()) {
                    nums.push_back(n);
                    idx += 1;
                } else {
                    break;
                }
            }
        }
        if idx < elements.len() {
            let gen = self.promote_to_generic();
            gen.reserve(elements.len() - idx);
            for elem in &elements[idx..] {
                gen.push_back(StoredValue::from_unknown(&env, elem)?);
            }
        }
        Ok(true)
    }

    #[napi(js_name = "addFirst")]
    pub fn add_first(&mut self, env: Env, element: Unknown<'_>) -> Result<()> {
        if let Backing::Numbers(ref mut nums) = self.backing {
            if let Some(n) = try_read_f64(env.raw(), element.raw()) {
                nums.push_front(n);
                return Ok(());
            }
            let val = StoredValue::from_unknown(&env, &element)?;
            self.promote_to_generic().push_front(val);
            return Ok(());
        }
        let val = StoredValue::from_unknown(&env, &element)?;
        if let Backing::Generic(ref mut g) = self.backing {
            g.push_front(val);
        }
        Ok(())
    }

    #[napi(js_name = "addLast")]
    pub fn add_last(&mut self, env: Env, element: Unknown<'_>) -> Result<()> {
        self.add(env, element)?;
        Ok(())
    }

    #[napi(js_name = "addAt")]
    pub fn add_at(&mut self, env: Env, index: i64, element: Unknown<'_>) -> Result<()> {
        let idx = self.check_insert_index(index)?;
        if let Backing::Numbers(ref mut nums) = self.backing {
            if let Some(n) = try_read_f64(env.raw(), element.raw()) {
                if idx == 0 {
                    nums.push_front(n);
                } else if idx == nums.len() {
                    nums.push_back(n);
                } else {
                    nums.insert(idx, n);
                }
                return Ok(());
            }
            let val = StoredValue::from_unknown(&env, &element)?;
            let gen = self.promote_to_generic();
            if idx == 0 {
                gen.push_front(val);
            } else if idx == gen.len() {
                gen.push_back(val);
            } else {
                gen.insert(idx, val);
            }
            return Ok(());
        }
        let val = StoredValue::from_unknown(&env, &element)?;
        if let Backing::Generic(ref mut gen) = self.backing {
            if idx == 0 {
                gen.push_front(val);
            } else if idx == gen.len() {
                gen.push_back(val);
            } else {
                gen.insert(idx, val);
            }
        }
        Ok(())
    }

    #[napi]
    pub fn get<'env>(&self, env: &'env Env, index: i64) -> Result<Unknown<'env>> {
        let idx = self.check_index(index)?;
        match &self.backing {
            Backing::Numbers(nums) => create_js_number(env, nums[idx]),
            Backing::Generic(gen) => gen[idx].to_unknown(env),
        }
    }

    #[napi(js_name = "getFirst")]
    pub fn get_first<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        match &self.backing {
            Backing::Numbers(nums) => match nums.front() {
                Some(&n) => create_js_number(env, n),
                None => Err(collection_empty_error("List is empty")),
            },
            Backing::Generic(gen) => match gen.front() {
                Some(v) => v.to_unknown(env),
                None => Err(collection_empty_error("List is empty")),
            },
        }
    }

    #[napi(js_name = "getLast")]
    pub fn get_last<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        match &self.backing {
            Backing::Numbers(nums) => match nums.back() {
                Some(&n) => create_js_number(env, n),
                None => Err(collection_empty_error("List is empty")),
            },
            Backing::Generic(gen) => match gen.back() {
                Some(v) => v.to_unknown(env),
                None => Err(collection_empty_error("List is empty")),
            },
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
        if let Backing::Numbers(ref mut nums) = self.backing {
            if let Some(n) = try_read_f64(env.raw(), element.raw()) {
                let old = std::mem::replace(&mut nums[idx], n);
                return create_js_number(env, old);
            }
            let new_val = StoredValue::from_unknown(env, &element)?;
            let gen = self.promote_to_generic();
            let old = std::mem::replace(&mut gen[idx], new_val);
            return old.to_unknown(env);
        }
        let new_val = StoredValue::from_unknown(env, &element)?;
        if let Backing::Generic(ref mut gen) = self.backing {
            let old = std::mem::replace(&mut gen[idx], new_val);
            return old.to_unknown(env);
        }
        unreachable!()
    }

    #[napi]
    pub fn remove(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let idx = match &self.backing {
            Backing::Numbers(nums) => {
                let Some(target) = try_read_f64(env.raw(), element.raw()) else {
                    return Ok(false);
                };
                nums.iter().position(|&n| n == target)
            }
            Backing::Generic(gen) => {
                let raw_env = env.raw();
                let raw_target = element.raw();
                let mut found = None;
                for (i, item) in gen.iter().enumerate() {
                    if item.strict_equals_raw(raw_env, raw_target)? {
                        found = Some(i);
                        break;
                    }
                }
                found
            }
        };
        if let Some(i) = idx {
            match &mut self.backing {
                Backing::Numbers(nums) => {
                    nums.remove(i);
                }
                Backing::Generic(gen) => {
                    gen.remove(i);
                }
            }
            Ok(true)
        } else {
            Ok(false)
        }
    }

    #[napi(js_name = "removeAt")]
    pub fn remove_at<'env>(&mut self, env: &'env Env, index: i64) -> Result<Unknown<'env>> {
        let idx = self.check_index(index)?;
        match &mut self.backing {
            Backing::Numbers(nums) => {
                let removed = if idx == 0 {
                    nums.pop_front()
                } else if idx == nums.len() - 1 {
                    nums.pop_back()
                } else {
                    nums.remove(idx)
                }
                .expect("checked index");
                create_js_number(env, removed)
            }
            Backing::Generic(gen) => {
                let removed = if idx == 0 {
                    gen.pop_front()
                } else if idx == gen.len() - 1 {
                    gen.pop_back()
                } else {
                    gen.remove(idx)
                }
                .expect("checked index");
                removed.to_unknown(env)
            }
        }
    }

    #[napi(js_name = "removeFirst")]
    pub fn remove_first<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        match &mut self.backing {
            Backing::Numbers(nums) => match nums.pop_front() {
                Some(n) => create_js_number(env, n),
                None => Err(collection_empty_error("List is empty")),
            },
            Backing::Generic(gen) => match gen.pop_front() {
                Some(v) => v.to_unknown(env),
                None => Err(collection_empty_error("List is empty")),
            },
        }
    }

    #[napi(js_name = "removeLast")]
    pub fn remove_last<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        match &mut self.backing {
            Backing::Numbers(nums) => match nums.pop_back() {
                Some(n) => create_js_number(env, n),
                None => Err(collection_empty_error("List is empty")),
            },
            Backing::Generic(gen) => match gen.pop_back() {
                Some(v) => v.to_unknown(env),
                None => Err(collection_empty_error("List is empty")),
            },
        }
    }

    #[napi(js_name = "indexOf")]
    pub fn index_of(&self, env: Env, element: Unknown<'_>) -> Result<i64> {
        match &self.backing {
            Backing::Numbers(nums) => {
                let Some(target) = try_read_f64(env.raw(), element.raw()) else {
                    return Ok(-1);
                };
                Ok(match nums.iter().position(|&n| n == target) {
                    Some(i) => i as i64,
                    None => -1,
                })
            }
            Backing::Generic(gen) => {
                let raw_env = env.raw();
                let raw_target = element.raw();
                for (i, item) in gen.iter().enumerate() {
                    if item.strict_equals_raw(raw_env, raw_target)? {
                        return Ok(i as i64);
                    }
                }
                Ok(-1)
            }
        }
    }

    #[napi(js_name = "lastIndexOf")]
    pub fn last_index_of(&self, env: Env, element: Unknown<'_>) -> Result<i64> {
        match &self.backing {
            Backing::Numbers(nums) => {
                let Some(target) = try_read_f64(env.raw(), element.raw()) else {
                    return Ok(-1);
                };
                Ok(match nums.iter().rposition(|&n| n == target) {
                    Some(i) => i as i64,
                    None => -1,
                })
            }
            Backing::Generic(gen) => {
                let raw_env = env.raw();
                let raw_target = element.raw();
                for (i, item) in gen.iter().enumerate().rev() {
                    if item.strict_equals_raw(raw_env, raw_target)? {
                        return Ok(i as i64);
                    }
                }
                Ok(-1)
            }
        }
    }

    #[napi]
    pub fn contains(&self, env: Env, element: Unknown<'_>) -> Result<bool> {
        match &self.backing {
            Backing::Numbers(nums) => {
                let Some(target) = try_read_f64(env.raw(), element.raw()) else {
                    return Ok(false);
                };
                // SameValueZero matching Array.prototype.includes (NaN == NaN, -0 == 0).
                if target.is_nan() {
                    return Ok(nums.iter().any(|n| n.is_nan()));
                }
                Ok(nums.iter().any(|&n| n == target))
            }
            Backing::Generic(gen) => {
                let target = StoredValue::from_unknown(&env, &element)?;
                let raw_env = env.raw();
                for item in gen {
                    if item.same_value_zero(raw_env, &target)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
        }
    }

    #[napi]
    pub fn size(&self) -> u32 {
        self.len() as u32
    }

    #[napi(js_name = "isEmpty")]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[napi]
    pub fn clear(&mut self) {
        self.backing = Backing::Numbers(VecDeque::new());
    }

    #[napi]
    pub fn slice<'env>(
        &self,
        env: &'env Env,
        from_index: i64,
        to_index: i64,
    ) -> Result<Vec<Unknown<'env>>> {
        let len = self.len() as i64;
        if from_index < 0 || to_index > len || from_index > to_index {
            return Err(invalid_index_range_error());
        }
        let mut out = Vec::with_capacity((to_index - from_index) as usize);
        match &self.backing {
            Backing::Numbers(nums) => {
                for &n in nums
                    .iter()
                    .skip(from_index as usize)
                    .take((to_index - from_index) as usize)
                {
                    out.push(create_js_number(env, n)?);
                }
            }
            Backing::Generic(gen) => {
                for item in gen
                    .iter()
                    .skip(from_index as usize)
                    .take((to_index - from_index) as usize)
                {
                    out.push(item.to_unknown(env)?);
                }
            }
        }
        Ok(out)
    }

    #[napi(js_name = "toArray")]
    pub fn to_array<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        let mut out = Vec::with_capacity(self.len());
        match &self.backing {
            Backing::Numbers(nums) => {
                for &n in nums {
                    out.push(create_js_number(env, n)?);
                }
            }
            Backing::Generic(gen) => {
                for item in gen {
                    out.push(item.to_unknown(env)?);
                }
            }
        }
        Ok(out)
    }
}
