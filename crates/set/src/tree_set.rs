//! Native sorted `NavigableSet` with an O(log n) `BTreeMap` fast path for
//! homogeneous comparable elements (`null`, `undefined`, `number`, `string`,
//! `bigint`, `boolean`, `Date`) and an ordered `Vec` path for custom JS
//! comparators or non-comparable single elements.

use std::collections::BTreeMap;
use std::ops::Bound;

use napi::bindgen_prelude::Unknown;
use napi::{sys, Env, Result};
use napi_derive::napi;
use ts_collections_core::{
    collection_empty_error, comparator_required_error, compare_with_optional_comparator,
    DefaultOrdKey, NonNullishKind, StoredValue,
};

#[napi]
pub struct NativeTreeSet {
    btree: BTreeMap<DefaultOrdKey, StoredValue>,
    active_kind: Option<NonNullishKind>,
    fallback: Vec<StoredValue>,
    comparator: Option<StoredValue>,
}

impl Default for NativeTreeSet {
    fn default() -> Self {
        Self {
            btree: BTreeMap::new(),
            active_kind: None,
            fallback: Vec::new(),
            comparator: None,
        }
    }
}

impl NativeTreeSet {
    #[inline]
    fn using_btree(&self) -> bool {
        self.comparator.is_none() && self.fallback.is_empty()
    }

    fn key_for_lookup(
        &self,
        env: sys::napi_env,
        element: &StoredValue,
    ) -> Result<Option<DefaultOrdKey>> {
        let Some(dk) = DefaultOrdKey::try_from_stored(env, element)? else {
            return Ok(None);
        };
        if let (Some(active), Some(k)) = (self.active_kind, dk.non_nullish_kind()) {
            if active != k {
                return Err(comparator_required_error("element"));
            }
        }
        Ok(Some(dk))
    }

    fn find_fallback_index(&self, env: sys::napi_env, element: &StoredValue) -> Result<isize> {
        let mut low: isize = 0;
        let mut high: isize = self.fallback.len() as isize - 1;

        while low <= high {
            let mid = ((low + high) / 2) as usize;
            let cmp = compare_with_optional_comparator(
                env,
                self.comparator.as_ref(),
                element,
                &self.fallback[mid],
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

    fn lower_fallback_index(&self, env: sys::napi_env, element: &StoredValue) -> Result<isize> {
        let index = self.find_fallback_index(env, element)?;
        if index >= 0 {
            Ok(index - 1)
        } else {
            Ok(-index - 2)
        }
    }

    fn higher_fallback_index(&self, env: sys::napi_env, element: &StoredValue) -> Result<isize> {
        let index = self.find_fallback_index(env, element)?;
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
            btree: BTreeMap::new(),
            active_kind: None,
            fallback: Vec::new(),
            comparator: cmp,
        })
    }

    #[napi]
    pub fn add(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let raw_env = env.raw();
        let val = StoredValue::from_unknown(&env, &element)?;

        if self.using_btree() {
            match DefaultOrdKey::try_from_stored(raw_env, &val)? {
                Some(dk) => {
                    if let Some(nk) = dk.non_nullish_kind() {
                        match self.active_kind {
                            Some(active) if active != nk => {
                                return Err(comparator_required_error("element"));
                            }
                            None => self.active_kind = Some(nk),
                            _ => {}
                        }
                    }
                    if self.btree.contains_key(&dk) {
                        return Ok(false);
                    }
                    self.btree.insert(dk, val);
                    return Ok(true);
                }
                None => {
                    if self.btree.is_empty() {
                        self.fallback.push(val);
                        return Ok(true);
                    }
                    return Err(comparator_required_error("element"));
                }
            }
        }

        let index = self.find_fallback_index(raw_env, &val)?;
        if index >= 0 {
            return Ok(false);
        }
        let insertion_index = (-index - 1) as usize;
        self.fallback.insert(insertion_index, val);
        Ok(true)
    }

    #[napi]
    pub fn remove(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let val = StoredValue::from_unknown(&env, &element)?;
        if self.using_btree() {
            if self.btree.is_empty() {
                return Ok(false);
            }
            let Some(dk) = self.key_for_lookup(env.raw(), &val)? else {
                return Err(comparator_required_error("element"));
            };
            let removed = self.btree.remove(&dk).is_some();
            self.refresh_active_kind();
            return Ok(removed);
        }
        let index = self.find_fallback_index(env.raw(), &val)?;
        if index < 0 {
            return Ok(false);
        }
        self.fallback.remove(index as usize);
        Ok(true)
    }

    #[napi]
    pub fn contains(&self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let val = StoredValue::from_unknown(&env, &element)?;
        if self.using_btree() {
            if self.btree.is_empty() {
                return Ok(false);
            }
            let Some(dk) = self.key_for_lookup(env.raw(), &val)? else {
                return Err(comparator_required_error("element"));
            };
            return Ok(self.btree.contains_key(&dk));
        }
        Ok(self.find_fallback_index(env.raw(), &val)? >= 0)
    }

    #[napi]
    pub fn size(&self) -> u32 {
        (self.btree.len() + self.fallback.len()) as u32
    }

    #[napi(js_name = "isEmpty")]
    pub fn is_empty(&self) -> bool {
        self.btree.is_empty() && self.fallback.is_empty()
    }

    #[napi]
    pub fn clear(&mut self) {
        self.btree.clear();
        self.active_kind = None;
        self.fallback.clear();
    }

    #[napi(js_name = "toArray")]
    pub fn to_array<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        if self.using_btree() {
            let mut out = Vec::with_capacity(self.btree.len());
            for value in self.btree.values() {
                out.push(value.to_unknown(env)?);
            }
            return Ok(out);
        }
        let mut out = Vec::with_capacity(self.fallback.len());
        for value in &self.fallback {
            out.push(value.to_unknown(env)?);
        }
        Ok(out)
    }

    #[napi(js_name = "descendingToArray")]
    pub fn descending_to_array<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        if self.using_btree() {
            let mut out = Vec::with_capacity(self.btree.len());
            for value in self.btree.values().rev() {
                out.push(value.to_unknown(env)?);
            }
            return Ok(out);
        }
        let mut out = Vec::with_capacity(self.fallback.len());
        for value in self.fallback.iter().rev() {
            out.push(value.to_unknown(env)?);
        }
        Ok(out)
    }

    #[napi]
    pub fn first<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        if self.using_btree() {
            return match self.btree.first_key_value() {
                Some((_, v)) => v.to_unknown(env),
                None => Err(collection_empty_error("Set is empty")),
            };
        }
        match self.fallback.first() {
            Some(v) => v.to_unknown(env),
            None => Err(collection_empty_error("Set is empty")),
        }
    }

    #[napi]
    pub fn last<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        if self.using_btree() {
            return match self.btree.last_key_value() {
                Some((_, v)) => v.to_unknown(env),
                None => Err(collection_empty_error("Set is empty")),
            };
        }
        match self.fallback.last() {
            Some(v) => v.to_unknown(env),
            None => Err(collection_empty_error("Set is empty")),
        }
    }

    #[napi(js_name = "pollFirst")]
    pub fn poll_first<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        if self.using_btree() {
            let Some((_, v)) = self.btree.pop_first() else {
                return StoredValue::Undefined.to_unknown(env);
            };
            self.refresh_active_kind();
            return v.to_unknown(env);
        }
        if self.fallback.is_empty() {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.fallback.remove(0).to_unknown(env)
    }

    #[napi(js_name = "pollLast")]
    pub fn poll_last<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        if self.using_btree() {
            let Some((_, v)) = self.btree.pop_last() else {
                return StoredValue::Undefined.to_unknown(env);
            };
            self.refresh_active_kind();
            return v.to_unknown(env);
        }
        match self.fallback.pop() {
            Some(v) => v.to_unknown(env),
            None => StoredValue::Undefined.to_unknown(env),
        }
    }

    #[napi]
    pub fn lower<'env>(&self, env: &'env Env, element: Unknown<'_>) -> Result<Unknown<'env>> {
        let val = StoredValue::from_unknown(env, &element)?;
        if self.using_btree() {
            if self.btree.is_empty() {
                return StoredValue::Undefined.to_unknown(env);
            }
            let Some(dk) = self.key_for_lookup(env.raw(), &val)? else {
                return Err(comparator_required_error("element"));
            };
            return match self.btree.range((Bound::Unbounded, Bound::Excluded(dk))).next_back() {
                Some((_, found)) => found.to_unknown(env),
                None => StoredValue::Undefined.to_unknown(env),
            };
        }
        let index = self.lower_fallback_index(env.raw(), &val)?;
        if index < 0 {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.fallback[index as usize].to_unknown(env)
    }

    #[napi]
    pub fn floor<'env>(&self, env: &'env Env, element: Unknown<'_>) -> Result<Unknown<'env>> {
        let val = StoredValue::from_unknown(env, &element)?;
        if self.using_btree() {
            if self.btree.is_empty() {
                return StoredValue::Undefined.to_unknown(env);
            }
            let Some(dk) = self.key_for_lookup(env.raw(), &val)? else {
                return Err(comparator_required_error("element"));
            };
            return match self.btree.range((Bound::Unbounded, Bound::Included(dk))).next_back() {
                Some((_, found)) => found.to_unknown(env),
                None => StoredValue::Undefined.to_unknown(env),
            };
        }
        let index = self.find_fallback_index(env.raw(), &val)?;
        if index >= 0 {
            return self.fallback[index as usize].to_unknown(env);
        }
        let floor_index = -index - 2;
        if floor_index < 0 {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.fallback[floor_index as usize].to_unknown(env)
    }

    #[napi]
    pub fn ceiling<'env>(&self, env: &'env Env, element: Unknown<'_>) -> Result<Unknown<'env>> {
        let val = StoredValue::from_unknown(env, &element)?;
        if self.using_btree() {
            if self.btree.is_empty() {
                return StoredValue::Undefined.to_unknown(env);
            }
            let Some(dk) = self.key_for_lookup(env.raw(), &val)? else {
                return Err(comparator_required_error("element"));
            };
            return match self.btree.range((Bound::Included(dk), Bound::Unbounded)).next() {
                Some((_, found)) => found.to_unknown(env),
                None => StoredValue::Undefined.to_unknown(env),
            };
        }
        let index = self.find_fallback_index(env.raw(), &val)?;
        if index >= 0 {
            return self.fallback[index as usize].to_unknown(env);
        }
        let ceiling_index = (-index - 1) as usize;
        if ceiling_index >= self.fallback.len() {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.fallback[ceiling_index].to_unknown(env)
    }

    #[napi]
    pub fn higher<'env>(&self, env: &'env Env, element: Unknown<'_>) -> Result<Unknown<'env>> {
        let val = StoredValue::from_unknown(env, &element)?;
        if self.using_btree() {
            if self.btree.is_empty() {
                return StoredValue::Undefined.to_unknown(env);
            }
            let Some(dk) = self.key_for_lookup(env.raw(), &val)? else {
                return Err(comparator_required_error("element"));
            };
            return match self.btree.range((Bound::Excluded(dk), Bound::Unbounded)).next() {
                Some((_, found)) => found.to_unknown(env),
                None => StoredValue::Undefined.to_unknown(env),
            };
        }
        let index = self.higher_fallback_index(env.raw(), &val)? as usize;
        if index >= self.fallback.len() {
            return StoredValue::Undefined.to_unknown(env);
        }
        self.fallback[index].to_unknown(env)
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
        if self.using_btree() {
            if self.btree.is_empty() {
                return Ok(Vec::new());
            }
            let Some(dfe) = self.key_for_lookup(raw_env, &fe)? else {
                return Err(comparator_required_error("element"));
            };
            let Some(dte) = self.key_for_lookup(raw_env, &te)? else {
                return Err(comparator_required_error("element"));
            };
            if dfe > dte || (dfe == dte && !(from_inclusive && to_inclusive)) {
                return Ok(Vec::new());
            }
            let lo = if from_inclusive {
                Bound::Included(dfe)
            } else {
                Bound::Excluded(dfe)
            };
            let hi = if to_inclusive {
                Bound::Included(dte)
            } else {
                Bound::Excluded(dte)
            };
            let mut out = Vec::new();
            for (_, v) in self.btree.range((lo, hi)) {
                out.push(v.to_unknown(env)?);
            }
            return Ok(out);
        }

        let mut out = Vec::new();
        for value in &self.fallback {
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
        if self.using_btree() {
            if self.btree.is_empty() {
                return Ok(Vec::new());
            }
            let Some(dte) = self.key_for_lookup(raw_env, &te)? else {
                return Err(comparator_required_error("element"));
            };
            let hi = if inclusive {
                Bound::Included(dte)
            } else {
                Bound::Excluded(dte)
            };
            let mut out = Vec::new();
            for (_, v) in self.btree.range((Bound::Unbounded, hi)) {
                out.push(v.to_unknown(env)?);
            }
            return Ok(out);
        }

        let mut out = Vec::new();
        for value in &self.fallback {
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
        if self.using_btree() {
            if self.btree.is_empty() {
                return Ok(Vec::new());
            }
            let Some(dfe) = self.key_for_lookup(raw_env, &fe)? else {
                return Err(comparator_required_error("element"));
            };
            let lo = if inclusive {
                Bound::Included(dfe)
            } else {
                Bound::Excluded(dfe)
            };
            let mut out = Vec::new();
            for (_, v) in self.btree.range((lo, Bound::Unbounded)) {
                out.push(v.to_unknown(env)?);
            }
            return Ok(out);
        }

        let mut out = Vec::new();
        for value in &self.fallback {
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
        if self.using_btree() {
            if self.btree.is_empty() {
                return Ok(false);
            }
            let mut keep_keys = std::collections::BTreeSet::new();
            for val in &keep_values {
                let stored = StoredValue::from_unknown(&env, val)?;
                let Some(dk) = self.key_for_lookup(raw_env, &stored)? else {
                    return Err(comparator_required_error("element"));
                };
                keep_keys.insert(dk);
            }
            let before = self.btree.len();
            self.btree.retain(|k, _| keep_keys.contains(k));
            self.refresh_active_kind();
            return Ok(self.btree.len() < before);
        }

        let mut kept_targets = Vec::with_capacity(keep_values.len());
        for val in &keep_values {
            kept_targets.push(StoredValue::from_unknown(&env, val)?);
        }

        let before = self.fallback.len();
        let mut next = Vec::with_capacity(before);
        for value in self.fallback.drain(..) {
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
        self.fallback = next;
        Ok(self.fallback.len() < before)
    }
}
