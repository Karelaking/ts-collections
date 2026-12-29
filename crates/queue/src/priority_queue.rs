//! Native binary min-heap `PriorityQueue` with optional JS comparator callback.

use std::cmp::Ordering;

use napi::bindgen_prelude::Unknown;
use napi::{sys, Env, Result};
use napi_derive::napi;
use ts_collections_core::{compare_with_optional_comparator, StoredValue};

#[napi]
pub struct NativePriorityQueue {
    heap: Vec<StoredValue>,
    comparator: Option<StoredValue>,
}

impl Default for NativePriorityQueue {
    fn default() -> Self {
        Self {
            heap: Vec::new(),
            comparator: None,
        }
    }
}

impl NativePriorityQueue {
    fn cmp(&self, env: sys::napi_env, a: &StoredValue, b: &StoredValue) -> Result<f64> {
        compare_with_optional_comparator(env, self.comparator.as_ref(), a, b, "element")
    }

    fn sift_up(&mut self, env: sys::napi_env, mut index: usize) -> Result<()> {
        while index > 0 {
            let parent = (index - 1) / 2;
            let ord = self.cmp(env, &self.heap[index], &self.heap[parent])?;
            if ord >= 0.0 {
                break;
            }
            self.heap.swap(index, parent);
            index = parent;
        }
        Ok(())
    }

    fn sift_down(&mut self, env: sys::napi_env, mut index: usize) -> Result<()> {
        let len = self.heap.len();
        loop {
            let left = index * 2 + 1;
            let right = index * 2 + 2;
            let mut smallest = index;

            if left < len && self.cmp(env, &self.heap[left], &self.heap[smallest])? < 0.0 {
                smallest = left;
            }
            if right < len && self.cmp(env, &self.heap[right], &self.heap[smallest])? < 0.0 {
                smallest = right;
            }
            if smallest == index {
                break;
            }
            self.heap.swap(index, smallest);
            index = smallest;
        }
        Ok(())
    }

    fn restore_heap(&mut self, env: sys::napi_env, index: usize) -> Result<()> {
        if index > 0 {
            let parent = (index - 1) / 2;
            if self.cmp(env, &self.heap[index], &self.heap[parent])? < 0.0 {
                return self.sift_up(env, index);
            }
        }
        self.sift_down(env, index)
    }
}

#[napi]
impl NativePriorityQueue {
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
            heap: Vec::new(),
            comparator: cmp,
        })
    }

    #[napi]
    pub fn offer(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let val = StoredValue::from_unknown(&env, &element)?;
        self.heap.push(val);
        let last = self.heap.len() - 1;
        if let Err(err) = self.sift_up(env.raw(), last) {
            // Roll back insertion if comparator throws (e.g. ComparatorRequiredError).
            self.heap.pop();
            return Err(err);
        }
        Ok(true)
    }

    #[napi]
    pub fn poll<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        if self.heap.is_empty() {
            return StoredValue::Undefined.to_unknown(env);
        }
        let root = self.heap.swap_remove(0);
        if !self.heap.is_empty() {
            self.sift_down(env.raw(), 0)?;
        }
        root.to_unknown(env)
    }

    #[napi]
    pub fn peek<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.heap.first() {
            Some(v) => v.to_unknown(env),
            None => StoredValue::Undefined.to_unknown(env),
        }
    }

    #[napi]
    pub fn size(&self) -> u32 {
        self.heap.len() as u32
    }

    #[napi(js_name = "isEmpty")]
    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }

    #[napi]
    pub fn clear(&mut self) {
        self.heap.clear();
    }

    #[napi]
    pub fn contains(&self, env: Env, element: Unknown<'_>) -> Result<bool> {
        // Matches Array.prototype.includes (SameValueZero).
        let target = StoredValue::from_unknown(&env, &element)?;
        let raw_env = env.raw();
        for item in &self.heap {
            if item.same_value_zero(raw_env, &target)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    #[napi]
    pub fn remove(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let target = StoredValue::from_unknown(&env, &element)?;
        let raw_env = env.raw();
        let mut found = None;
        for (i, item) in self.heap.iter().enumerate() {
            if item.strict_equals(raw_env, &target)? {
                found = Some(i);
                break;
            }
        }
        let Some(index) = found else {
            return Ok(false);
        };
        let last = self.heap.pop();
        if let Some(val) = last {
            if index < self.heap.len() {
                self.heap[index] = val;
                self.restore_heap(raw_env, index)?;
            }
        }
        Ok(true)
    }

    #[napi(js_name = "toArray")]
    pub fn to_array<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        let raw_env = env.raw();
        let mut snapshot = self.heap.clone();
        let mut sort_err: Option<napi::Error> = None;

        snapshot.sort_by(|a, b| {
            if sort_err.is_some() {
                return Ordering::Equal;
            }
            match compare_with_optional_comparator(raw_env, self.comparator.as_ref(), a, b, "element") {
                Ok(n) if n < 0.0 => Ordering::Less,
                Ok(n) if n > 0.0 => Ordering::Greater,
                Ok(_) => Ordering::Equal,
                Err(e) => {
                    sort_err = Some(e);
                    Ordering::Equal
                }
            }
        });

        if let Some(err) = sort_err {
            return Err(err);
        }

        let mut out = Vec::with_capacity(snapshot.len());
        for item in &snapshot {
            out.push(item.to_unknown(env)?);
        }
        Ok(out)
    }
}
