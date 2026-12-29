//! Native sorted `NavigableSet` storage backed by a binary-search ordered Vec.

use napi::bindgen_prelude::Unknown;
use napi::{sys, Env, Result};
use napi_derive::napi;
use ts_collections_core::{
    collection_empty_error, compare_with_optional_comparator, StoredValue,
};

#[napi]
pub struct NativeTreeSet {
    ordered_values: Vec<StoredValue>,
    comparator: Option<StoredValue>,
}

impl Default for NativeTreeSet {
    fn default() -> Self {
        Self {
            ordered_values: Vec::new(),
            comparator: None,
        }
    }
}

impl NativeTreeSet {
    fn find_index(&self, env: sys::napi_env, element: &StoredValue) -> Result<isize> {
        let mut low: isize = 0;
        let mut high: isize = self.ordered_values.len() as isize - 1;

        while low <= high {
            let mid = ((low + high) / 2) as usize;
            let cmp = compare_with_optional_comparator(
                env,
                self.comparator.as_ref(),
                element,
                &self.ordered_values[mid],
                "element",
            )?;
            if cmp == 0.0 {
                return Ok(mid as isize);
            }
            if cmp < 0.0 {
                high = mid as isize - 1;
            } else {
                low = mid as isize + 1;
            }
        }
        Ok(-(low + 1))
    }

    fn lower_index(&self, env: sys::napi_env, element: &StoredValue) -> Result<isize> {
        let index = self.find_index(env, element)?;
        if index >= 0 {
            Ok(index - 1)
        } else {
            Ok(-index - 2)
        }
    }

    fn higher_index(&self, env: sys::napi_env, element: &StoredValue) -> Result<isize> {
        let index = self.find_index(env, element)?;
        if index >= 0 {
            Ok(index + 1)
        } else {
            Ok(-index - 1)
        }
    }
}

#[napi]
impl NativeTreeSet {
    #[napi(constructor)]
    pub fn new(env: Env, comparator: Option<Unknown<'_>>) -> Result<Self> {
        let cmp = match comparator {
            Some(c) => {
                let stored = StoredValue::from_unknown(&env, &c)?;
                match stored {
                    StoredValue::Undefined | StoredValue::Null => None,
                    other => Some(other),
                }
            }
            None => None,
        };
        Ok(Self {
            ordered_values: Vec::new(),
            comparator: cmp,
        })
    }

    #[napi]
    pub fn add(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let val = StoredValue::from_unknown(&env, &element)?;
        let index = self.find_index(env.raw(), &val)?;
        if index >= 0 {
            return Ok(false);
        }
        let insertion_index = (-index - 1) as usize;
        self.ordered_values.insert(insertion_index, val);
        Ok(true)
    }

    #[napi]
    pub fn remove(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let val = StoredValue::from_unknown(&env, &element)?;
        let index = self.find_index(env.raw(), &val)?;
        if index < 0 {
            return Ok(false);
        }
        self.ordered_values.remove(index as usize);
        Ok(true)
    }

    #[napi]
    pub fn contains(&self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let val = StoredValue::from_unknown(&env, &element)?;
        Ok(self.find_index(env.raw(), &val)? >= 0)
    }

    #[napi]
    pub fn size(&self) -> u32 {
        self.ordered_values.len() as u32
    }

    #[napi(js_name = "isEmpty")]
    pub fn is_empty(&self) -> bool {
        self.ordered_values.is_empty()
    }

    #[napi]
    pub fn clear(&mut self) {
        self.ordered_values.clear();
    }

    #[napi(js_name = "toArray")]
    pub fn to_array<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        let mut out = Vec::with_capacity(self.ordered_values.len());
        for value in &self.ordered_values {
            out.push(value.to_unknown(env)?);
        }
        Ok(out)
    }

    #[napi(js_name = "descendingToArray")]
    pub fn descending_to_array<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        let mut out = Vec::with_capacity(self.ordered_values.len());
        for value in self.ordered_values.iter().rev() {
            out.push(value.to_unknown(env)?);
        }
        Ok(out)
    }

    #[napi]
    pub fn first<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.ordered_values.first() {
            Some(v) => v.to_unknown(env),
            None => Err(collection_empty_error("Set is empty")),
        }
    }

    #[napi]
    pub fn last<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.ordered_values.last() {
            Some(v) => v.to_unknown(env),
            None => Err(collection_empty_error("Set is empty")),
        }
    }

    #[napi(js_name = "pollFirst")]
    pub fn poll_first<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        if self.ordered_values.is_empty() {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.ordered_values.remove(0).to_unknown(env)
    }

    #[napi(js_name = "pollLast")]
    pub fn poll_last<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.ordered_values.pop() {
            Some(v) => v.to_unknown(env),
            None => StoredValue::Undefined.to_unknown(env),
        }
    }

    #[napi]
    pub fn lower<'env>(&self, env: &'env Env, element: Unknown<'_>) -> Result<Unknown<'env>> {
        let val = StoredValue::from_unknown(env, &element)?;
        let index = self.lower_index(env.raw(), &val)?;
        if index < 0 {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.ordered_values[index as usize].to_unknown(env)
    }

    #[napi]
    pub fn floor<'env>(&self, env: &'env Env, element: Unknown<'_>) -> Result<Unknown<'env>> {
        let val = StoredValue::from_unknown(env, &element)?;
        let index = self.find_index(env.raw(), &val)?;
        if index >= 0 {
            return self.ordered_values[index as usize].to_unknown(env);
        }
        let floor_index = -index - 2;
        if floor_index < 0 {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.ordered_values[floor_index as usize].to_unknown(env)
    }

    #[napi]
    pub fn ceiling<'env>(&self, env: &'env Env, element: Unknown<'_>) -> Result<Unknown<'env>> {
        let val = StoredValue::from_unknown(env, &element)?;
        let index = self.find_index(env.raw(), &val)?;
        if index >= 0 {
            return self.ordered_values[index as usize].to_unknown(env);
        }
        let ceiling_index = (-index - 1) as usize;
        if ceiling_index >= self.ordered_values.len() {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.ordered_values[ceiling_index].to_unknown(env)
    }

    #[napi]
    pub fn higher<'env>(&self, env: &'env Env, element: Unknown<'_>) -> Result<Unknown<'env>> {
        let val = StoredValue::from_unknown(env, &element)?;
        let index = self.higher_index(env.raw(), &val)? as usize;
        if index >= self.ordered_values.len() {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.ordered_values[index].to_unknown(env)
    }

    #[napi(js_name = "subSetValues")]
    pub fn sub_set_values<'env>(
        &self,
        env: &'env Env,
        from_element: Unknown<'_>,
        to_element: Unknown<'_>,
        from_inclusive: bool,
        to_inclusive: bool,
    ) -> Result<Vec<Unknown<'env>>> {
        let raw_env = env.raw();
        let fe = StoredValue::from_unknown(env, &from_element)?;
        let te = StoredValue::from_unknown(env, &to_element)?;
        let mut out = Vec::new();
        for value in &self.ordered_values {
            let from_cmp = compare_with_optional_comparator(
                raw_env,
                self.comparator.as_ref(),
                value,
                &fe,
                "element",
            )?;
            let to_cmp = compare_with_optional_comparator(
                raw_env,
                self.comparator.as_ref(),
                value,
                &te,
                "element",
            )?;
            let in_lower = if from_inclusive {
                from_cmp >= 0.0
            } else {
                from_cmp > 0.0
            };
            let in_upper = if to_inclusive {
                to_cmp <= 0.0
            } else {
                to_cmp < 0.0
            };
            if in_lower && in_upper {
                out.push(value.to_unknown(env)?);
            }
        }
        Ok(out)
    }

    #[napi(js_name = "headSetValues")]
    pub fn head_set_values<'env>(
        &self,
        env: &'env Env,
        to_element: Unknown<'_>,
        inclusive: bool,
    ) -> Result<Vec<Unknown<'env>>> {
        let raw_env = env.raw();
        let te = StoredValue::from_unknown(env, &to_element)?;
        let mut out = Vec::new();
        for value in &self.ordered_values {
            let cmp = compare_with_optional_comparator(
                raw_env,
                self.comparator.as_ref(),
                value,
                &te,
                "element",
            )?;
            if cmp < 0.0 || (inclusive && cmp == 0.0) {
                out.push(value.to_unknown(env)?);
            } else {
                break;
            }
        }
        Ok(out)
    }

    #[napi(js_name = "tailSetValues")]
    pub fn tail_set_values<'env>(
        &self,
        env: &'env Env,
        from_element: Unknown<'_>,
        inclusive: bool,
    ) -> Result<Vec<Unknown<'env>>> {
        let raw_env = env.raw();
        let fe = StoredValue::from_unknown(env, &from_element)?;
        let mut out = Vec::new();
        for value in &self.ordered_values {
            let cmp = compare_with_optional_comparator(
                raw_env,
                self.comparator.as_ref(),
                value,
                &fe,
                "element",
            )?;
            if cmp > 0.0 || (inclusive && cmp == 0.0) {
                out.push(value.to_unknown(env)?);
            }
        }
        Ok(out)
    }

    #[napi(js_name = "retainValues")]
    pub fn retain_values(&mut self, env: Env, keep_values: Vec<Unknown<'_>>) -> Result<bool> {
        let raw_env = env.raw();
        let mut kept_targets = Vec::with_capacity(keep_values.len());
        for val in &keep_values {
            kept_targets.push(StoredValue::from_unknown(&env, val)?);
        }

        let before = self.ordered_values.len();
        let mut next = Vec::with_capacity(before);
        for value in self.ordered_values.drain(..) {
            let mut found = false;
            for candidate in &kept_targets {
                let cmp = compare_with_optional_comparator(
                    raw_env,
                    self.comparator.as_ref(),
                    &value,
                    candidate,
                    "element",
                )?;
                if cmp == 0.0 {
                    found = true;
                    break;
                }
            }
            if found {
                next.push(value);
            }
        }
        self.ordered_values = next;
        Ok(self.ordered_values.len() < before)
    }
}
