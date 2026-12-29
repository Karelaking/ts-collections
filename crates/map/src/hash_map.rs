//! Native insertion-ordered `HashMap` preserving JS `SameValueZero` key equality
//! and strict (`===`) value equality with O(1) average lookup/insert/remove.

use napi::bindgen_prelude::Unknown;
use napi::{sys, Env, JsValue, Result};
use napi_derive::napi;
use rustc_hash::FxHashMap;
use ts_collections_core::{create_js_tuple2, ObjectIdTable, PrimitiveKey, StoredValue};

struct EntryNode {
    key: StoredValue,
    value: StoredValue,
    prev: Option<usize>,
    next: Option<usize>,
    key_kind: KeyKind,
}

enum KeyKind {
    Primitive(PrimitiveKey),
    ObjectId(u64),
    SymbolFallback,
}

#[napi]
pub struct NativeHashMap {
    nodes: Vec<Option<EntryNode>>,
    free_slots: Vec<usize>,
    head: Option<usize>,
    tail: Option<usize>,
    len: usize,
    prim_index: FxHashMap<PrimitiveKey, usize>,
    obj_index: FxHashMap<u64, usize>,
    obj_ids: ObjectIdTable,
    symbol_slots: Vec<usize>,
}

impl Default for NativeHashMap {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeHashMap {
    fn find_slot(&self, env: sys::napi_env, key: &StoredValue) -> Result<Option<usize>> {
        if let Some(pk) = key.as_primitive_key() {
            return Ok(self.prim_index.get(&pk).copied());
        }
        let raw_key = key.to_raw(env)?;
        if let Some(id) = self.obj_ids.get_id(env, raw_key)? {
            return Ok(self.obj_index.get(&id).copied());
        }
        for &slot in &self.symbol_slots {
            if let Some(ref node) = self.nodes[slot] {
                if node.key.strict_equals(env, key)? {
                    return Ok(Some(slot));
                }
            }
        }
        Ok(None)
    }

    /// Zero-`napi_ref` lookup directly from a raw `napi_value`.
    fn find_slot_raw(&self, env: sys::napi_env, raw_key: sys::napi_value) -> Result<Option<usize>> {
        if let Some(pk) = StoredValue::try_primitive_key_from_raw(env, raw_key)? {
            return Ok(self.prim_index.get(&pk).copied());
        }
        if let Some(id) = self.obj_ids.get_id(env, raw_key)? {
            return Ok(self.obj_index.get(&id).copied());
        }
        for &slot in &self.symbol_slots {
            if let Some(ref node) = self.nodes[slot] {
                if node.key.strict_equals_raw(env, raw_key)? {
                    return Ok(Some(slot));
                }
            }
        }
        Ok(None)
    }

    fn alloc_slot(&mut self, node: EntryNode) -> usize {
        if let Some(slot) = self.free_slots.pop() {
            self.nodes[slot] = Some(node);
            slot
        } else {
            let slot = self.nodes.len();
            self.nodes.push(Some(node));
            slot
        }
    }

    fn link_tail(&mut self, slot: usize) {
        let old_tail = self.tail;
        if let Some(ref mut node) = self.nodes[slot] {
            node.prev = old_tail;
            node.next = None;
        }
        match old_tail {
            Some(t) => {
                if let Some(ref mut tail_node) = self.nodes[t] {
                    tail_node.next = Some(slot);
                }
            }
            None => self.head = Some(slot),
        }
        self.tail = Some(slot);
        self.len += 1;
    }

    fn unlink_and_take(&mut self, slot: usize) -> EntryNode {
        let node = self.nodes[slot].take().expect("hash map arena corruption");
        match node.prev {
            Some(p) => {
                if let Some(ref mut prev_node) = self.nodes[p] {
                    prev_node.next = node.next;
                }
            }
            None => self.head = node.next,
        }
        match node.next {
            Some(n) => {
                if let Some(ref mut next_node) = self.nodes[n] {
                    next_node.prev = node.prev;
                }
            }
            None => self.tail = node.prev,
        }
        self.len -= 1;
        self.free_slots.push(slot);

        match node.key_kind {
            KeyKind::Primitive(ref pk) => {
                self.prim_index.remove(pk);
            }
            KeyKind::ObjectId(id) => {
                self.obj_index.remove(&id);
            }
            KeyKind::SymbolFallback => {
                if let Some(pos) = self.symbol_slots.iter().position(|&s| s == slot) {
                    self.symbol_slots.swap_remove(pos);
                }
            }
        }
        node
    }
}

#[napi]
impl NativeHashMap {
    #[napi(constructor)]
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            free_slots: Vec::new(),
            head: None,
            tail: None,
            len: 0,
            prim_index: FxHashMap::default(),
            obj_index: FxHashMap::default(),
            obj_ids: ObjectIdTable::new(),
            symbol_slots: Vec::new(),
        }
    }

    #[napi]
    pub fn put<'env>(
        &mut self,
        env: &'env Env,
        key: Unknown<'_>,
        value: Unknown<'_>,
    ) -> Result<Unknown<'env>> {
        let raw_env = env.raw();
        let stored_key = StoredValue::from_unknown(env, &key)?;
        let stored_val = StoredValue::from_unknown(env, &value)?;

        if let Some(slot) = self.find_slot(raw_env, &stored_key)? {
            let old = std::mem::replace(
                &mut self.nodes[slot].as_mut().expect("valid slot").value,
                stored_val,
            );
            return old.to_unknown(env);
        }

        let key_kind = if let Some(pk) = stored_key.as_primitive_key() {
            KeyKind::Primitive(pk)
        } else {
            let raw_key = stored_key.to_raw(raw_env)?;
            match self.obj_ids.get_or_insert_id(raw_env, raw_key)? {
                Some(id) => KeyKind::ObjectId(id),
                None => KeyKind::SymbolFallback,
            }
        };

        let slot = self.alloc_slot(EntryNode {
            key: stored_key,
            value: stored_val,
            prev: None,
            next: None,
            key_kind,
        });

        match self.nodes[slot].as_ref().expect("valid slot").key_kind {
            KeyKind::Primitive(ref pk) => {
                self.prim_index.insert(pk.clone(), slot);
            }
            KeyKind::ObjectId(id) => {
                self.obj_index.insert(id, slot);
            }
            KeyKind::SymbolFallback => {
                self.symbol_slots.push(slot);
            }
        }
        self.link_tail(slot);
        StoredValue::Undefined.to_unknown(env)
    }

    #[napi]
    pub fn get<'env>(&self, env: &'env Env, key: Unknown<'_>) -> Result<Unknown<'env>> {
        if let Some(slot) = self.find_slot_raw(env.raw(), key.raw())? {
            return self.nodes[slot]
                .as_ref()
                .expect("valid slot")
                .value
                .to_unknown(env);
        }
        StoredValue::Undefined.to_unknown(env)
    }

    #[napi]
    pub fn remove<'env>(&mut self, env: &'env Env, key: Unknown<'_>) -> Result<Unknown<'env>> {
        if let Some(slot) = self.find_slot_raw(env.raw(), key.raw())? {
            let node = self.unlink_and_take(slot);
            return node.value.to_unknown(env);
        }
        StoredValue::Undefined.to_unknown(env)
    }

    #[napi(js_name = "containsKey")]
    pub fn contains_key(&self, env: Env, key: Unknown<'_>) -> Result<bool> {
        Ok(self.find_slot_raw(env.raw(), key.raw())?.is_some())
    }

    #[napi(js_name = "containsValue")]
    pub fn contains_value(&self, env: Env, value: Unknown<'_>) -> Result<bool> {
        let raw_env = env.raw();
        let raw_target = value.raw();
        let mut curr = self.head;
        while let Some(slot) = curr {
            let node = self.nodes[slot].as_ref().expect("valid slot");
            if node.value.strict_equals_raw(raw_env, raw_target)? {
                return Ok(true);
            }
            curr = node.next;
        }
        Ok(false)
    }

    #[napi]
    pub fn size(&self) -> u32 {
        self.len as u32
    }

    #[napi(js_name = "isEmpty")]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[napi]
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.free_slots.clear();
        self.head = None;
        self.tail = None;
        self.len = 0;
        self.prim_index.clear();
        self.obj_index.clear();
        self.obj_ids.clear();
        self.symbol_slots.clear();
    }

    #[napi]
    pub fn keys<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        let mut out = Vec::with_capacity(self.len);
        let mut curr = self.head;
        while let Some(slot) = curr {
            let node = self.nodes[slot].as_ref().expect("valid slot");
            out.push(node.key.to_unknown(env)?);
            curr = node.next;
        }
        Ok(out)
    }

    #[napi]
    pub fn values<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        let mut out = Vec::with_capacity(self.len);
        let mut curr = self.head;
        while let Some(slot) = curr {
            let node = self.nodes[slot].as_ref().expect("valid slot");
            out.push(node.value.to_unknown(env)?);
            curr = node.next;
        }
        Ok(out)
    }

    #[napi]
    pub fn entries<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        let mut out = Vec::with_capacity(self.len);
        let mut curr = self.head;
        while let Some(slot) = curr {
            let node = self.nodes[slot].as_ref().expect("valid slot");
            out.push(create_js_tuple2(env, &node.key, &node.value)?);
            curr = node.next;
        }
        Ok(out)
    }
}
