//! Native sorted `NavigableMap` with an O(log n) `BTreeMap` fast path for
//! homogeneous comparable keys (`null`, `undefined`, `number`, `string`,
//! `bigint`, `boolean`, `Date`) and an ordered `Vec` path for custom JS
//! comparators or non-comparable single keys.

use std::collections::BTreeMap;
use std::ops::Bound;

use napi::bindgen_prelude::Unknown;
use napi::{sys, Env, Result};
use napi_derive::napi;
use ts_collections_core::{
    collection_empty_error, comparator_required_error, compare_with_optional_comparator,
    create_js_tuple2, DefaultOrdKey, NonNullishKind, StoredValue,
};

#[napi]
pub struct NativeTreeMap {
    btree: BTreeMap<DefaultOrdKey, (StoredValue, StoredValue)>,
    active_kind: Option<NonNullishKind>,
    fallback: Vec<(StoredValue, StoredValue)>,
    comparator: Option<StoredValue>,
}

impl Default for NativeTreeMap {
    fn default() -> Self {
        Self {
            btree: BTreeMap::new(),
            active_kind: None,
            fallback: Vec::new(),
            comparator: None,
        }
    }
}

impl NativeTreeMap {
    #[inline]
    fn using_btree(&self) -> bool {
        self.comparator.is_none() && self.fallback.is_empty()
    }

    fn key_for_lookup(&self, env: sys::napi_env, key: &StoredValue) -> Result<Option<DefaultOrdKey>> {
        let Some(dk) = DefaultOrdKey::try_from_stored(env, key)? else {
            return Ok(None);
        };
        if let (Some(active), Some(k)) = (self.active_kind, dk.non_nullish_kind()) {
            if active != k {
                return Err(comparator_required_error("key"));
            }
        }
        Ok(Some(dk))
    }

    fn find_fallback_index(&self, env: sys::napi_env, key: &StoredValue) -> Result<isize> {
        let mut low: isize = 0;
        let mut high: isize = self.fallback.len() as isize - 1;

        while low <= high {
            let mid = ((low + high) / 2) as usize;
            let cmp = compare_with_optional_comparator(
                env,
                self.comparator.as_ref(),
                key,
                &self.fallback[mid].0,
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

    fn lower_fallback_index(&self, env: sys::napi_env, key: &StoredValue) -> Result<isize> {
        let index = self.find_fallback_index(env, key)?;
        if index >= 0 {
            Ok(index - 1)
        } else {
            Ok(-index - 2)
        }
    }

    fn higher_fallback_index(&self, env: sys::napi_env, key: &StoredValue) -> Result<isize> {
        let index = self.find_fallback_index(env, key)?;
        if index >= 0 {
            Ok(index + 1)
        } else {
            Ok(-index - 1)
        }
    }

    fn refresh_active_kind(&mut self) {
        if self.btree.is_empty() {
            self.active_kind = None;
        }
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
            btree: BTreeMap::new(),
            active_kind: None,
            fallback: Vec::new(),
            comparator: cmp,
        })
    }

    #[napi]
    pub fn size(&self) -> u32 {
        (self.btree.len() + self.fallback.len()) as u32
    }

    #[napi(js_name = "isEmpty")]
    pub fn is_empty(&self) -> bool {
        self.btree.is_empty() && self.fallback.is_empty()
    }

    #[napi(js_name = "containsKey")]
    pub fn contains_key(&self, env: Env, key: Unknown<'_>) -> Result<bool> {
        let k = StoredValue::from_unknown(&env, &key)?;
        if self.using_btree() {
            if self.btree.is_empty() {
                return Ok(false);
            }
            let Some(dk) = self.key_for_lookup(env.raw(), &k)? else {
                return Err(comparator_required_error("key"));
            };
            return Ok(self.btree.contains_key(&dk));
        }
        Ok(self.find_fallback_index(env.raw(), &k)? >= 0)
    }

    #[napi(js_name = "containsValue")]
    pub fn contains_value(&self, env: Env, value: Unknown<'_>) -> Result<bool> {
        let target = StoredValue::from_unknown(&env, &value)?;
        let raw_env = env.raw();
        if self.using_btree() {
            for (_, v) in self.btree.values() {
                if v.strict_equals(raw_env, &target)? {
                    return Ok(true);
                }
            }
            return Ok(false);
        }
        for (_, v) in &self.fallback {
            if v.strict_equals(raw_env, &target)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    #[napi]
    pub fn get<'env>(&self, env: &'env Env, key: Unknown<'_>) -> Result<Unknown<'env>> {
        let k = StoredValue::from_unknown(env, &key)?;
        if self.using_btree() {
            if self.btree.is_empty() {
                return StoredValue::Undefined.to_unknown(env);
            }
            let Some(dk) = self.key_for_lookup(env.raw(), &k)? else {
                return Err(comparator_required_error("key"));
            };
            return match self.btree.get(&dk) {
                Some((_, v)) => v.to_unknown(env),
                None => StoredValue::Undefined.to_unknown(env),
            };
        }
        let index = self.find_fallback_index(env.raw(), &k)?;
        if index < 0 {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.fallback[index as usize].1.to_unknown(env)
    }

    #[napi]
    pub fn put<'env>(
        &mut self,
        env: &'env Env,
        key: Unknown<'_>,
        value: Unknown<'_>,
    ) -> Result<Unknown<'env>> {
        let raw_env = env.raw();
        let k = StoredValue::from_unknown(env, &key)?;
        let v = StoredValue::from_unknown(env, &value)?;

        if self.using_btree() {
            match DefaultOrdKey::try_from_stored(raw_env, &k)? {
                Some(dk) => {
                    if let Some(nk) = dk.non_nullish_kind() {
                        match self.active_kind {
                            Some(active) if active != nk => {
                                return Err(comparator_required_error("key"));
                            }
                            None => self.active_kind = Some(nk),
                            _ => {}
                        }
                    }
                    let prev = self.btree.insert(dk, (k, v));
                    return match prev {
                        Some((_, old_val)) => old_val.to_unknown(env),
                        None => StoredValue::Undefined.to_unknown(env),
                    };
                }
                None => {
                    if self.btree.is_empty() {
                        self.fallback.push((k, v));
                        return StoredValue::Undefined.to_unknown(env);
                    }
                    return Err(comparator_required_error("key"));
                }
            }
        }

        let index = self.find_fallback_index(raw_env, &k)?;
        if index >= 0 {
            let idx = index as usize;
            let previous = std::mem::replace(&mut self.fallback[idx], (k, v)).1;
            return previous.to_unknown(env);
        }
        let insertion_index = (-index - 1) as usize;
        self.fallback.insert(insertion_index, (k, v));
        StoredValue::Undefined.to_unknown(env)
    }

    #[napi]
    pub fn remove<'env>(&mut self, env: &'env Env, key: Unknown<'_>) -> Result<Unknown<'env>> {
        let k = StoredValue::from_unknown(env, &key)?;
        if self.using_btree() {
            if self.btree.is_empty() {
                return StoredValue::Undefined.to_unknown(env);
            }
            let Some(dk) = self.key_for_lookup(env.raw(), &k)? else {
                return Err(comparator_required_error("key"));
            };
            let removed = self.btree.remove(&dk);
            self.refresh_active_kind();
            return match removed {
                Some((_, val)) => val.to_unknown(env),
                None => StoredValue::Undefined.to_unknown(env),
            };
        }
        let index = self.find_fallback_index(env.raw(), &k)?;
        if index < 0 {
            return StoredValue::Undefined.to_unknown(env);
        }
        let (_, removed_val) = self.fallback.remove(index as usize);
        removed_val.to_unknown(env)
    }

    #[napi]
    pub fn clear(&mut self) {
        self.btree.clear();
        self.active_kind = None;
        self.fallback.clear();
    }

    #[napi]
    pub fn keys<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        if self.using_btree() {
            let mut out = Vec::with_capacity(self.btree.len());
            for (k, _) in self.btree.values() {
                out.push(k.to_unknown(env)?);
            }
            return Ok(out);
        }
        let mut out = Vec::with_capacity(self.fallback.len());
        for (k, _) in &self.fallback {
            out.push(k.to_unknown(env)?);
        }
        Ok(out)
    }

    #[napi]
    pub fn values<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        if self.using_btree() {
            let mut out = Vec::with_capacity(self.btree.len());
            for (_, v) in self.btree.values() {
                out.push(v.to_unknown(env)?);
            }
            return Ok(out);
        }
        let mut out = Vec::with_capacity(self.fallback.len());
        for (_, v) in &self.fallback {
            out.push(v.to_unknown(env)?);
        }
        Ok(out)
    }

    #[napi]
    pub fn entries<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        if self.using_btree() {
            let mut out = Vec::with_capacity(self.btree.len());
            for (k, v) in self.btree.values() {
                out.push(create_js_tuple2(env, k, v)?);
            }
            return Ok(out);
        }
        let mut out = Vec::with_capacity(self.fallback.len());
        for (k, v) in &self.fallback {
            out.push(create_js_tuple2(env, k, v)?);
        }
        Ok(out)
    }

    #[napi(js_name = "firstKey")]
    pub fn first_key<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        if self.using_btree() {
            return match self.btree.first_key_value() {
                Some((_, (k, _))) => k.to_unknown(env),
                None => Err(collection_empty_error("Map is empty")),
            };
        }
        match self.fallback.first() {
            Some((k, _)) => k.to_unknown(env),
            None => Err(collection_empty_error("Map is empty")),
        }
    }

    #[napi(js_name = "lastKey")]
    pub fn last_key<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        if self.using_btree() {
            return match self.btree.last_key_value() {
                Some((_, (k, _))) => k.to_unknown(env),
                None => Err(collection_empty_error("Map is empty")),
            };
        }
        match self.fallback.last() {
            Some((k, _)) => k.to_unknown(env),
            None => Err(collection_empty_error("Map is empty")),
        }
    }

    #[napi(js_name = "firstEntry")]
    pub fn first_entry<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        if self.using_btree() {
            return match self.btree.first_key_value() {
                Some((_, (k, v))) => create_js_tuple2(env, k, v),
                None => Err(collection_empty_error("Map is empty")),
            };
        }
        match self.fallback.first() {
            Some((k, v)) => create_js_tuple2(env, k, v),
            None => Err(collection_empty_error("Map is empty")),
        }
    }

    #[napi(js_name = "lastEntry")]
    pub fn last_entry<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        if self.using_btree() {
            return match self.btree.last_key_value() {
                Some((_, (k, v))) => create_js_tuple2(env, k, v),
                None => Err(collection_empty_error("Map is empty")),
            };
        }
        match self.fallback.last() {
            Some((k, v)) => create_js_tuple2(env, k, v),
            None => Err(collection_empty_error("Map is empty")),
        }
    }

    #[napi(js_name = "pollFirstEntry")]
    pub fn poll_first_entry<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        if self.using_btree() {
            let Some((_, (k, v))) = self.btree.pop_first() else {
                return StoredValue::Undefined.to_unknown(env);
            };
            self.refresh_active_kind();
            return create_js_tuple2(env, &k, &v);
        }
        if self.fallback.is_empty() {
            return StoredValue::Undefined.to_unknown(env);
        }
        let (k, v) = self.fallback.remove(0);
        create_js_tuple2(env, &k, &v)
    }

    #[napi(js_name = "pollLastEntry")]
    pub fn poll_last_entry<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        if self.using_btree() {
            let Some((_, (k, v))) = self.btree.pop_last() else {
                return StoredValue::Undefined.to_unknown(env);
            };
            self.refresh_active_kind();
            return create_js_tuple2(env, &k, &v);
        }
        match self.fallback.pop() {
            Some((k, v)) => create_js_tuple2(env, &k, &v),
            None => StoredValue::Undefined.to_unknown(env),
        }
    }

    #[napi(js_name = "lowerKey")]
    pub fn lower_key<'env>(&self, env: &'env Env, key: Unknown<'_>) -> Result<Unknown<'env>> {
        let k = StoredValue::from_unknown(env, &key)?;
        if self.using_btree() {
            if self.btree.is_empty() {
                return StoredValue::Undefined.to_unknown(env);
            }
            let Some(dk) = self.key_for_lookup(env.raw(), &k)? else {
                return Err(comparator_required_error("key"));
            };
            return match self.btree.range((Bound::Unbounded, Bound::Excluded(dk))).next_back() {
                Some((_, (found, _))) => found.to_unknown(env),
                None => StoredValue::Undefined.to_unknown(env),
            };
        }
        let index = self.lower_fallback_index(env.raw(), &k)?;
        if index < 0 {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.fallback[index as usize].0.to_unknown(env)
    }

    #[napi(js_name = "floorKey")]
    pub fn floor_key<'env>(&self, env: &'env Env, key: Unknown<'_>) -> Result<Unknown<'env>> {
        let k = StoredValue::from_unknown(env, &key)?;
        if self.using_btree() {
            if self.btree.is_empty() {
                return StoredValue::Undefined.to_unknown(env);
            }
            let Some(dk) = self.key_for_lookup(env.raw(), &k)? else {
                return Err(comparator_required_error("key"));
            };
            return match self.btree.range((Bound::Unbounded, Bound::Included(dk))).next_back() {
                Some((_, (found, _))) => found.to_unknown(env),
                None => StoredValue::Undefined.to_unknown(env),
            };
        }
        let index = self.find_fallback_index(env.raw(), &k)?;
        if index >= 0 {
            return self.fallback[index as usize].0.to_unknown(env);
        }
        let floor_index = -index - 2;
        if floor_index < 0 {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.fallback[floor_index as usize].0.to_unknown(env)
    }

    #[napi(js_name = "ceilingKey")]
    pub fn ceiling_key<'env>(&self, env: &'env Env, key: Unknown<'_>) -> Result<Unknown<'env>> {
        let k = StoredValue::from_unknown(env, &key)?;
        if self.using_btree() {
            if self.btree.is_empty() {
                return StoredValue::Undefined.to_unknown(env);
            }
            let Some(dk) = self.key_for_lookup(env.raw(), &k)? else {
                return Err(comparator_required_error("key"));
            };
            return match self.btree.range((Bound::Included(dk), Bound::Unbounded)).next() {
                Some((_, (found, _))) => found.to_unknown(env),
                None => StoredValue::Undefined.to_unknown(env),
            };
        }
        let index = self.find_fallback_index(env.raw(), &k)?;
        if index >= 0 {
            return self.fallback[index as usize].0.to_unknown(env);
        }
        let ceiling_index = (-index - 1) as usize;
        if ceiling_index >= self.fallback.len() {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.fallback[ceiling_index].0.to_unknown(env)
    }

    #[napi(js_name = "higherKey")]
    pub fn higher_key<'env>(&self, env: &'env Env, key: Unknown<'_>) -> Result<Unknown<'env>> {
        let k = StoredValue::from_unknown(env, &key)?;
        if self.using_btree() {
            if self.btree.is_empty() {
                return StoredValue::Undefined.to_unknown(env);
            }
            let Some(dk) = self.key_for_lookup(env.raw(), &k)? else {
                return Err(comparator_required_error("key"));
            };
            return match self.btree.range((Bound::Excluded(dk), Bound::Unbounded)).next() {
                Some((_, (found, _))) => found.to_unknown(env),
                None => StoredValue::Undefined.to_unknown(env),
            };
        }
        let index = self.higher_fallback_index(env.raw(), &k)? as usize;
        if index >= self.fallback.len() {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.fallback[index].0.to_unknown(env)
    }

    #[napi(js_name = "subMapEntries")]
    pub fn sub_map_entries<'env>(
        &self,
        env: &'env Env,
        from_key: Unknown<'_>,
        to_key: Unknown<'_>,
        from_inclusive: bool,
        to_inclusive: bool,
    ) -> Result<Vec<Unknown<'env>>> {
        let raw_env = env.raw();
        let fk = StoredValue::from_unknown(env, &from_key)?;
        let tk = StoredValue::from_unknown(env, &to_key)?;
        if self.using_btree() {
            if self.btree.is_empty() {
                return Ok(Vec::new());
            }
            let Some(dfk) = self.key_for_lookup(raw_env, &fk)? else {
                return Err(comparator_required_error("key"));
            };
            let Some(dtk) = self.key_for_lookup(raw_env, &tk)? else {
                return Err(comparator_required_error("key"));
            };
            if dfk > dtk || (dfk == dtk && !(from_inclusive && to_inclusive)) {
                return Ok(Vec::new());
            }
            let lo = if from_inclusive {
                Bound::Included(dfk)
            } else {
                Bound::Excluded(dfk)
            };
            let hi = if to_inclusive {
                Bound::Included(dtk)
            } else {
                Bound::Excluded(dtk)
            };
            let mut out = Vec::new();
            for (_, (k, v)) in self.btree.range((lo, hi)) {
                out.push(create_js_tuple2(env, k, v)?);
            }
            return Ok(out);
        }

        let mut out = Vec::new();
        for (k, v) in &self.fallback {
            let from_cmp =
                compare_with_optional_comparator(raw_env, self.comparator.as_ref(), k, &fk, "key")?;
            let to_cmp =
                compare_with_optional_comparator(raw_env, self.comparator.as_ref(), k, &tk, "key")?;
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
                out.push(create_js_tuple2(env, k, v)?);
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
    ) -> Result<Vec<Unknown<'env>>> {
        let raw_env = env.raw();
        let tk = StoredValue::from_unknown(env, &to_key)?;
        if self.using_btree() {
            if self.btree.is_empty() {
                return Ok(Vec::new());
            }
            let Some(dtk) = self.key_for_lookup(raw_env, &tk)? else {
                return Err(comparator_required_error("key"));
            };
            let hi = if inclusive {
                Bound::Included(dtk)
            } else {
                Bound::Excluded(dtk)
            };
            let mut out = Vec::new();
            for (_, (k, v)) in self.btree.range((Bound::Unbounded, hi)) {
                out.push(create_js_tuple2(env, k, v)?);
            }
            return Ok(out);
        }

        let mut out = Vec::new();
        for (k, v) in &self.fallback {
            let cmp =
                compare_with_optional_comparator(raw_env, self.comparator.as_ref(), k, &tk, "key")?;
            if cmp < 0.0 || (inclusive && cmp == 0.0) {
                out.push(create_js_tuple2(env, k, v)?);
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
    ) -> Result<Vec<Unknown<'env>>> {
        let raw_env = env.raw();
        let fk = StoredValue::from_unknown(env, &from_key)?;
        if self.using_btree() {
            if self.btree.is_empty() {
                return Ok(Vec::new());
            }
            let Some(dfk) = self.key_for_lookup(raw_env, &fk)? else {
                return Err(comparator_required_error("key"));
            };
            let lo = if inclusive {
                Bound::Included(dfk)
            } else {
                Bound::Excluded(dfk)
            };
            let mut out = Vec::new();
            for (_, (k, v)) in self.btree.range((lo, Bound::Unbounded)) {
                out.push(create_js_tuple2(env, k, v)?);
            }
            return Ok(out);
        }

        let mut out = Vec::new();
        for (k, v) in &self.fallback {
            let cmp =
                compare_with_optional_comparator(raw_env, self.comparator.as_ref(), k, &fk, "key")?;
            if cmp > 0.0 || (inclusive && cmp == 0.0) {
                out.push(create_js_tuple2(env, k, v)?);
            }
        }
        Ok(out)
    }
}
