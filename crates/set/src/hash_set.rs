//! Native insertion-ordered `HashSet` preserving JS `SameValueZero` equality
//! with O(1) average add/remove/contains.

use napi::bindgen_prelude::Unknown;
use napi::{sys, Env, JsValue, Result};
use napi_derive::napi;
use rustc_hash::FxHashMap;
use ts_collections_core::{ObjectIdTable, PrimitiveKey, StoredValue};

enum ElemKind {
    Primitive(PrimitiveKey),
    ObjectId(u64),
    SymbolFallback,
}

struct ElemNode {
    value: StoredValue,
    prev: Option<usize>,
    next: Option<usize>,
    kind: ElemKind,
}

#[napi]
pub struct NativeHashSet {
    nodes: Vec<Option<ElemNode>>,
    free_slots: Vec<usize>,
    head: Option<usize>,
    tail: Option<usize>,
    len: usize,
    prim_index: FxHashMap<PrimitiveKey, usize>,
    obj_index: FxHashMap<u64, usize>,
    obj_ids: ObjectIdTable,
    symbol_slots: Vec<usize>,
}

impl Default for NativeHashSet {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeHashSet {
    fn find_slot(&self, env: sys::napi_env, value: &StoredValue) -> Result<Option<usize>> {
        if let Some(pk) = value.as_primitive_key() {
            return Ok(self.prim_index.get(&pk).copied());
        }
        let raw = value.to_raw(env)?;
        if let Some(id) = self.obj_ids.get_id(env, raw)? {
            return Ok(self.obj_index.get(&id).copied());
        }
        for &slot in &self.symbol_slots {
            if let Some(ref node) = self.nodes[slot] {
                if node.value.strict_equals(env, value)? {
                    return Ok(Some(slot));
                }
            }
        }
        Ok(None)
    }

    fn find_slot_raw(&self, env: sys::napi_env, raw_val: sys::napi_value) -> Result<Option<usize>> {
        if let Some(pk) = StoredValue::try_primitive_key_from_raw(env, raw_val)? {
            return Ok(self.prim_index.get(&pk).copied());
        }
        if let Some(id) = self.obj_ids.get_id(env, raw_val)? {
            return Ok(self.obj_index.get(&id).copied());
        }
        for &slot in &self.symbol_slots {
            if let Some(ref node) = self.nodes[slot] {
                if node.value.strict_equals_raw(env, raw_val)? {
                    return Ok(Some(slot));
                }
            }
        }
        Ok(None)
    }

    fn alloc_slot(&mut self, node: ElemNode) -> usize {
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

    fn unlink_and_take(&mut self, slot: usize) {
        let node = self.nodes[slot].take().expect("hash set arena corruption");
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

        match node.kind {
            ElemKind::Primitive(ref pk) => {
                self.prim_index.remove(pk);
            }
            ElemKind::ObjectId(id) => {
                self.obj_index.remove(&id);
            }
            ElemKind::SymbolFallback => {
                if let Some(pos) = self.symbol_slots.iter().position(|&s| s == slot) {
                    self.symbol_slots.swap_remove(pos);
                }
            }
        }
    }
}

#[napi]
impl NativeHashSet {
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
    pub fn add(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let raw_env = env.raw();
        let stored = StoredValue::from_unknown(&env, &element)?;
        if self.find_slot(raw_env, &stored)?.is_some() {
            return Ok(false);
        }

        let kind = if let Some(pk) = stored.as_primitive_key() {
            ElemKind::Primitive(pk)
        } else {
            let raw = stored.to_raw(raw_env)?;
            match self.obj_ids.get_or_insert_id(raw_env, raw)? {
                Some(id) => ElemKind::ObjectId(id),
                None => ElemKind::SymbolFallback,
            }
        };

        let slot = self.alloc_slot(ElemNode {
            value: stored,
            prev: None,
            next: None,
            kind,
        });

        match self.nodes[slot].as_ref().expect("valid slot").kind {
            ElemKind::Primitive(ref pk) => {
                self.prim_index.insert(pk.clone(), slot);
            }
            ElemKind::ObjectId(id) => {
                self.obj_index.insert(id, slot);
            }
            ElemKind::SymbolFallback => {
                self.symbol_slots.push(slot);
            }
        }
        self.link_tail(slot);
        Ok(true)
    }

    #[napi]
    pub fn remove(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        if let Some(slot) = self.find_slot_raw(env.raw(), element.raw())? {
            self.unlink_and_take(slot);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    #[napi]
    pub fn contains(&self, env: Env, element: Unknown<'_>) -> Result<bool> {
        Ok(self.find_slot_raw(env.raw(), element.raw())?.is_some())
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

    #[napi(js_name = "toArray")]
    pub fn to_array<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        let mut out = Vec::with_capacity(self.len);
        let mut curr = self.head;
        while let Some(slot) = curr {
            let node = self.nodes[slot].as_ref().expect("valid slot");
            out.push(node.value.to_unknown(env)?);
            curr = node.next;
        }
        Ok(out)
    }
}
