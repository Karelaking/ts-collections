//! Native sorted `NavigableMap` storage backed by a binary-search ordered Vec.

use napi::bindgen_prelude::Unknown;
use napi::{sys, Env, Result};
use napi_derive::napi;
use ts_collections_core::{
    collection_empty_error, compare_with_optional_comparator, StoredValue,
};

#[napi]
pub struct NativeTreeMap {
    ordered_entries: Vec<(StoredValue, StoredValue)>,
    comparator: Option<StoredValue>,
}

impl Default for NativeTreeMap {
    fn default() -> Self {
        Self {
            ordered_entries: Vec::new(),
            comparator: None,
        }
    }
}

impl NativeTreeMap {
    fn find_key_index(&self, env: sys::napi_env, key: &StoredValue) -> Result<isize> {
        let mut low: isize = 0;
        let mut high: isize = self.ordered_entries.len() as isize - 1;

        while low <= high {
            let mid = ((low + high) / 2) as usize;
            let cmp = compare_with_optional_comparator(
                env,
                self.comparator.as_ref(),
                key,
                &self.ordered_entries[mid].0,
                "key",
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

    fn lower_index(&self, env: sys::napi_env, key: &StoredValue) -> Result<isize> {
        let index = self.find_key_index(env, key)?;
        if index >= 0 {
            Ok(index - 1)
        } else {
            Ok(-index - 2)
        }
    }

    fn higher_index(&self, env: sys::napi_env, key: &StoredValue) -> Result<isize> {
        let index = self.find_key_index(env, key)?;
        if index >= 0 {
            Ok(index + 1)
        } else {
            Ok(-index - 1)
        }
    }

    fn entry_to_pair<'env>(
        env: &'env Env,
        entry: &(StoredValue, StoredValue),
    ) -> Result<Vec<Unknown<'env>>> {
        Ok(vec![entry.0.to_unknown(env)?, entry.1.to_unknown(env)?])
    }
}

#[napi]
impl NativeTreeMap {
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
            ordered_entries: Vec::new(),
            comparator: cmp,
        })
    }

    #[napi]
    pub fn size(&self) -> u32 {
        self.ordered_entries.len() as u32
    }

    #[napi(js_name = "isEmpty")]
    pub fn is_empty(&self) -> bool {
        self.ordered_entries.is_empty()
    }

    #[napi(js_name = "containsKey")]
    pub fn contains_key(&self, env: Env, key: Unknown<'_>) -> Result<bool> {
        let k = StoredValue::from_unknown(&env, &key)?;
        Ok(self.find_key_index(env.raw(), &k)? >= 0)
    }

    #[napi(js_name = "containsValue")]
    pub fn contains_value(&self, env: Env, value: Unknown<'_>) -> Result<bool> {
        let target = StoredValue::from_unknown(&env, &value)?;
        let raw_env = env.raw();
        for (_, v) in &self.ordered_entries {
            if v.strict_equals(raw_env, &target)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    #[napi]
    pub fn get<'env>(&self, env: &'env Env, key: Unknown<'_>) -> Result<Unknown<'env>> {
        let k = StoredValue::from_unknown(env, &key)?;
        let index = self.find_key_index(env.raw(), &k)?;
        if index < 0 {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.ordered_entries[index as usize].1.to_unknown(env)
    }

    #[napi]
    pub fn put<'env>(
        &mut self,
        env: &'env Env,
        key: Unknown<'_>,
        value: Unknown<'_>,
    ) -> Result<Unknown<'env>> {
        let k = StoredValue::from_unknown(env, &key)?;
        let v = StoredValue::from_unknown(env, &value)?;
        let index = self.find_key_index(env.raw(), &k)?;
        if index >= 0 {
            let idx = index as usize;
            let previous = std::mem::replace(&mut self.ordered_entries[idx], (k, v)).1;
            return previous.to_unknown(env);
        }
        let insertion_index = (-index - 1) as usize;
        self.ordered_entries.insert(insertion_index, (k, v));
        StoredValue::Undefined.to_unknown(env)
    }

    #[napi]
    pub fn remove<'env>(&mut self, env: &'env Env, key: Unknown<'_>) -> Result<Unknown<'env>> {
        let k = StoredValue::from_unknown(env, &key)?;
        let index = self.find_key_index(env.raw(), &k)?;
        if index < 0 {
            return StoredValue::Undefined.to_unknown(env);
        }
        let (_, removed_val) = self.ordered_entries.remove(index as usize);
        removed_val.to_unknown(env)
    }

    #[napi]
    pub fn clear(&mut self) {
        self.ordered_entries.clear();
    }

    #[napi]
    pub fn keys<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        let mut out = Vec::with_capacity(self.ordered_entries.len());
        for (k, _) in &self.ordered_entries {
            out.push(k.to_unknown(env)?);
        }
        Ok(out)
    }

    #[napi]
    pub fn values<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        let mut out = Vec::with_capacity(self.ordered_entries.len());
        for (_, v) in &self.ordered_entries {
            out.push(v.to_unknown(env)?);
        }
        Ok(out)
    }

    #[napi]
    pub fn entries<'env>(&self, env: &'env Env) -> Result<Vec<Vec<Unknown<'env>>>> {
        let mut out = Vec::with_capacity(self.ordered_entries.len());
        for entry in &self.ordered_entries {
            out.push(Self::entry_to_pair(env, entry)?);
        }
        Ok(out)
    }

    #[napi(js_name = "firstKey")]
    pub fn first_key<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.ordered_entries.first() {
            Some((k, _)) => k.to_unknown(env),
            None => Err(collection_empty_error("Map is empty")),
        }
    }

    #[napi(js_name = "lastKey")]
    pub fn last_key<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.ordered_entries.last() {
            Some((k, _)) => k.to_unknown(env),
            None => Err(collection_empty_error("Map is empty")),
        }
    }

    #[napi(js_name = "firstEntry")]
    pub fn first_entry<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        match self.ordered_entries.first() {
            Some(entry) => Self::entry_to_pair(env, entry),
            None => Err(collection_empty_error("Map is empty")),
        }
    }

    #[napi(js_name = "lastEntry")]
    pub fn last_entry<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        match self.ordered_entries.last() {
            Some(entry) => Self::entry_to_pair(env, entry),
            None => Err(collection_empty_error("Map is empty")),
        }
    }

    #[napi(js_name = "pollFirstEntry")]
    pub fn poll_first_entry<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        if self.ordered_entries.is_empty() {
            return StoredValue::Undefined.to_unknown(env);
        }
        let entry = self.ordered_entries.remove(0);
        let pair = Self::entry_to_pair(env, &entry)?;
        create_js_pair(env, pair)
    }

    #[napi(js_name = "pollLastEntry")]
    pub fn poll_last_entry<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.ordered_entries.pop() {
            Some(entry) => {
                let pair = Self::entry_to_pair(env, &entry)?;
                create_js_pair(env, pair)
            }
            None => StoredValue::Undefined.to_unknown(env),
        }
    }

    #[napi(js_name = "lowerKey")]
    pub fn lower_key<'env>(&self, env: &'env Env, key: Unknown<'_>) -> Result<Unknown<'env>> {
        let k = StoredValue::from_unknown(env, &key)?;
        let index = self.lower_index(env.raw(), &k)?;
        if index < 0 {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.ordered_entries[index as usize].0.to_unknown(env)
    }

    #[napi(js_name = "floorKey")]
    pub fn floor_key<'env>(&self, env: &'env Env, key: Unknown<'_>) -> Result<Unknown<'env>> {
        let k = StoredValue::from_unknown(env, &key)?;
        let index = self.find_key_index(env.raw(), &k)?;
        if index >= 0 {
            return self.ordered_entries[index as usize].0.to_unknown(env);
        }
        let floor_index = -index - 2;
        if floor_index < 0 {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.ordered_entries[floor_index as usize].0.to_unknown(env)
    }

    #[napi(js_name = "ceilingKey")]
    pub fn ceiling_key<'env>(&self, env: &'env Env, key: Unknown<'_>) -> Result<Unknown<'env>> {
        let k = StoredValue::from_unknown(env, &key)?;
        let index = self.find_key_index(env.raw(), &k)?;
        if index >= 0 {
            return self.ordered_entries[index as usize].0.to_unknown(env);
        }
        let ceiling_index = (-index - 1) as usize;
        if ceiling_index >= self.ordered_entries.len() {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.ordered_entries[ceiling_index].0.to_unknown(env)
    }

    #[napi(js_name = "higherKey")]
    pub fn higher_key<'env>(&self, env: &'env Env, key: Unknown<'_>) -> Result<Unknown<'env>> {
        let k = StoredValue::from_unknown(env, &key)?;
        let index = self.higher_index(env.raw(), &k)? as usize;
        if index >= self.ordered_entries.len() {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.ordered_entries[index].0.to_unknown(env)
    }

    #[napi(js_name = "subMapEntries")]
    pub fn sub_map_entries<'env>(
        &self,
        env: &'env Env,
        from_key: Unknown<'_>,
        to_key: Unknown<'_>,
        from_inclusive: bool,
        to_inclusive: bool,
    ) -> Result<Vec<Vec<Unknown<'env>>>> {
        let raw_env = env.raw();
        let fk = StoredValue::from_unknown(env, &from_key)?;
        let tk = StoredValue::from_unknown(env, &to_key)?;
        let mut out = Vec::new();
        for entry in &self.ordered_entries {
            let from_cmp = compare_with_optional_comparator(
                raw_env,
                self.comparator.as_ref(),
                &entry.0,
                &fk,
                "key",
            )?;
            let to_cmp = compare_with_optional_comparator(
                raw_env,
                self.comparator.as_ref(),
                &entry.0,
                &tk,
                "key",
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
                out.push(Self::entry_to_pair(env, entry)?);
            }
        }
        Ok(out)
    }

    #[napi(js_name = "headMapEntries")]
    pub fn head_map_entries<'env>(
        &self,
        env: &'env Env,
        to_key: Unknown<'_>,
        inclusive: bool,
    ) -> Result<Vec<Vec<Unknown<'env>>>> {
        let raw_env = env.raw();
        let tk = StoredValue::from_unknown(env, &to_key)?;
        let mut out = Vec::new();
        for entry in &self.ordered_entries {
            let cmp = compare_with_optional_comparator(
                raw_env,
                self.comparator.as_ref(),
                &entry.0,
                &tk,
                "key",
            )?;
            if cmp < 0.0 || (inclusive && cmp == 0.0) {
                out.push(Self::entry_to_pair(env, entry)?);
            } else {
                break;
            }
        }
        Ok(out)
    }

    #[napi(js_name = "tailMapEntries")]
    pub fn tail_map_entries<'env>(
        &self,
        env: &'env Env,
        from_key: Unknown<'_>,
        inclusive: bool,
    ) -> Result<Vec<Vec<Unknown<'env>>>> {
        let raw_env = env.raw();
        let fk = StoredValue::from_unknown(env, &from_key)?;
        let mut out = Vec::new();
        for entry in &self.ordered_entries {
            let cmp = compare_with_optional_comparator(
                raw_env,
                self.comparator.as_ref(),
                &entry.0,
                &fk,
                "key",
            )?;
            if cmp > 0.0 || (inclusive && cmp == 0.0) {
                out.push(Self::entry_to_pair(env, entry)?);
            }
        }
        Ok(out)
    }
}

fn create_js_pair<'env>(env: &'env Env, pair: Vec<Unknown<'env>>) -> Result<Unknown<'env>> {
    use napi::JsValue;
    let raw_env = env.raw();
    let mut arr: sys::napi_value = std::ptr::null_mut();
    let status = unsafe { sys::napi_create_array_with_length(raw_env, pair.len(), &mut arr) };
    if status != sys::Status::napi_ok {
        return Err(napi::Error::from_status(napi::Status::from(status)));
    }
    for (idx, item) in pair.iter().enumerate() {
        let status = unsafe { sys::napi_set_element(raw_env, arr, idx as u32, item.raw()) };
        if status != sys::Status::napi_ok {
            return Err(napi::Error::from_status(napi::Status::from(status)));
        }
    }
    Ok(unsafe { Unknown::from_raw_unchecked(raw_env, arr) })
}
