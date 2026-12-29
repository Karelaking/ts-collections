//! Native doubly-linked list backed by a safe Rust arena with O(1) end operations
//! and midpoint-optimized index traversal.

use napi::bindgen_prelude::Unknown;
use napi::{Env, Result};
use napi_derive::napi;
use ts_collections_core::{
    collection_empty_error, index_out_of_bounds_error, invalid_index_range_error, StoredValue,
};

struct Node {
    value: StoredValue,
    prev: Option<usize>,
    next: Option<usize>,
}

#[napi]
pub struct NativeLinkedList {
    nodes: Vec<Option<Node>>,
    free_list: Vec<usize>,
    head: Option<usize>,
    tail: Option<usize>,
    len: usize,
}

impl Default for NativeLinkedList {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeLinkedList {
    fn alloc_node(&mut self, node: Node) -> usize {
        if let Some(slot) = self.free_list.pop() {
            self.nodes[slot] = Some(node);
            slot
        } else {
            let slot = self.nodes.len();
            self.nodes.push(Some(node));
            slot
        }
    }

    fn take_node(&mut self, slot: usize) -> Node {
        self.free_list.push(slot);
        self.nodes[slot].take().expect("linked list arena corruption")
    }

    fn node_ref(&self, slot: usize) -> &Node {
        self.nodes[slot].as_ref().expect("linked list arena corruption")
    }

    fn node_mut(&mut self, slot: usize) -> &mut Node {
        self.nodes[slot].as_mut().expect("linked list arena corruption")
    }

    fn node_at(&self, index: usize) -> Option<usize> {
        if index >= self.len {
            return None;
        }
        if index < self.len / 2 {
            let mut curr = self.head;
            for _ in 0..index {
                curr = self.node_ref(curr?).next;
            }
            curr
        } else {
            let mut curr = self.tail;
            for _ in (index + 1..self.len).rev() {
                curr = self.node_ref(curr?).prev;
            }
            curr
        }
    }

    fn unlink(&mut self, slot: usize) -> StoredValue {
        let node = self.take_node(slot);
        match node.prev {
            Some(prev_slot) => self.node_mut(prev_slot).next = node.next,
            None => self.head = node.next,
        }
        match node.next {
            Some(next_slot) => self.node_mut(next_slot).prev = node.prev,
            None => self.tail = node.prev,
        }
        self.len -= 1;
        node.value
    }

    fn check_index(&self, index: i64) -> Result<usize> {
        if index < 0 || index >= self.len as i64 {
            return Err(index_out_of_bounds_error(index));
        }
        Ok(index as usize)
    }

    fn check_insert_index(&self, index: i64) -> Result<usize> {
        if index < 0 || index > self.len as i64 {
            return Err(index_out_of_bounds_error(index));
        }
        Ok(index as usize)
    }

    pub fn push_front_value(&mut self, value: StoredValue) {
        let old_head = self.head;
        let slot = self.alloc_node(Node {
            value,
            prev: None,
            next: old_head,
        });
        match old_head {
            Some(h) => self.node_mut(h).prev = Some(slot),
            None => self.tail = Some(slot),
        }
        self.head = Some(slot);
        self.len += 1;
    }

    pub fn push_back_value(&mut self, value: StoredValue) {
        let old_tail = self.tail;
        let slot = self.alloc_node(Node {
            value,
            prev: old_tail,
            next: None,
        });
        match old_tail {
            Some(t) => self.node_mut(t).next = Some(slot),
            None => self.head = Some(slot),
        }
        self.tail = Some(slot);
        self.len += 1;
    }

    pub fn pop_front_value(&mut self) -> Option<StoredValue> {
        let head = self.head?;
        Some(self.unlink(head))
    }

    pub fn pop_back_value(&mut self) -> Option<StoredValue> {
        let tail = self.tail?;
        Some(self.unlink(tail))
    }
}

#[napi]
impl NativeLinkedList {
    #[napi(constructor)]
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            free_list: Vec::new(),
            head: None,
            tail: None,
            len: 0,
        }
    }

    #[napi]
    pub fn add(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        self.push_back_value(StoredValue::from_unknown(&env, &element)?);
        Ok(true)
    }

    #[napi(js_name = "addFirst")]
    pub fn add_first(&mut self, env: Env, element: Unknown<'_>) -> Result<()> {
        self.push_front_value(StoredValue::from_unknown(&env, &element)?);
        Ok(())
    }

    #[napi(js_name = "addLast")]
    pub fn add_last(&mut self, env: Env, element: Unknown<'_>) -> Result<()> {
        self.push_back_value(StoredValue::from_unknown(&env, &element)?);
        Ok(())
    }

    #[napi(js_name = "addAt")]
    pub fn add_at(&mut self, env: Env, index: i64, element: Unknown<'_>) -> Result<()> {
        let idx = self.check_insert_index(index)?;
        let value = StoredValue::from_unknown(&env, &element)?;
        if idx == self.len {
            self.push_back_value(value);
            return Ok(());
        }
        if idx == 0 {
            self.push_front_value(value);
            return Ok(());
        }
        let next_slot = self.node_at(idx).expect("checked insert index");
        let prev_slot = self.node_ref(next_slot).prev;
        let new_slot = self.alloc_node(Node {
            value,
            prev: prev_slot,
            next: Some(next_slot),
        });
        if let Some(p) = prev_slot {
            self.node_mut(p).next = Some(new_slot);
        }
        self.node_mut(next_slot).prev = Some(new_slot);
        self.len += 1;
        Ok(())
    }

    #[napi]
    pub fn get<'env>(&self, env: &'env Env, index: i64) -> Result<Unknown<'env>> {
        let idx = self.check_index(index)?;
        let slot = self.node_at(idx).expect("checked index");
        self.node_ref(slot).value.to_unknown(env)
    }

    #[napi(js_name = "getFirst")]
    pub fn get_first<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.head {
            Some(h) => self.node_ref(h).value.to_unknown(env),
            None => Err(collection_empty_error("List is empty")),
        }
    }

    #[napi(js_name = "getLast")]
    pub fn get_last<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.tail {
            Some(t) => self.node_ref(t).value.to_unknown(env),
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
        let slot = self.node_at(idx).expect("checked index");
        let new_val = StoredValue::from_unknown(env, &element)?;
        let old_val = std::mem::replace(&mut self.node_mut(slot).value, new_val);
        old_val.to_unknown(env)
    }

    #[napi(js_name = "removeFirst")]
    pub fn remove_first<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.pop_front_value() {
            Some(val) => val.to_unknown(env),
            None => Err(collection_empty_error("List is empty")),
        }
    }

    #[napi(js_name = "removeLast")]
    pub fn remove_last<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.pop_back_value() {
            Some(val) => val.to_unknown(env),
            None => Err(collection_empty_error("List is empty")),
        }
    }

    #[napi]
    pub fn remove(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let target = StoredValue::from_unknown(&env, &element)?;
        let raw_env = env.raw();
        let mut curr = self.head;
        while let Some(slot) = curr {
            let eq = self.node_ref(slot).value.strict_equals(raw_env, &target)?;
            if eq {
                self.unlink(slot);
                return Ok(true);
            }
            curr = self.node_ref(slot).next;
        }
        Ok(false)
    }

    #[napi(js_name = "removeAt")]
    pub fn remove_at<'env>(&mut self, env: &'env Env, index: i64) -> Result<Unknown<'env>> {
        let idx = self.check_index(index)?;
        if idx == 0 {
            return self.remove_first(env);
        }
        if idx == self.len - 1 {
            return self.remove_last(env);
        }
        let slot = self.node_at(idx).expect("checked index");
        self.unlink(slot).to_unknown(env)
    }

    #[napi(js_name = "indexOf")]
    pub fn index_of(&self, env: Env, element: Unknown<'_>) -> Result<i64> {
        let target = StoredValue::from_unknown(&env, &element)?;
        let raw_env = env.raw();
        let mut curr = self.head;
        let mut idx = 0i64;
        while let Some(slot) = curr {
            let node = self.node_ref(slot);
            if node.value.strict_equals(raw_env, &target)? {
                return Ok(idx);
            }
            curr = node.next;
            idx += 1;
        }
        Ok(-1)
    }

    #[napi(js_name = "lastIndexOf")]
    pub fn last_index_of(&self, env: Env, element: Unknown<'_>) -> Result<i64> {
        let target = StoredValue::from_unknown(&env, &element)?;
        let raw_env = env.raw();
        let mut curr = self.tail;
        let mut idx = self.len as i64 - 1;
        while let Some(slot) = curr {
            let node = self.node_ref(slot);
            if node.value.strict_equals(raw_env, &target)? {
                return Ok(idx);
            }
            curr = node.prev;
            idx -= 1;
        }
        Ok(-1)
    }

    #[napi]
    pub fn contains(&self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let target = StoredValue::from_unknown(&env, &element)?;
        let raw_env = env.raw();
        let mut curr = self.head;
        while let Some(slot) = curr {
            let node = self.node_ref(slot);
            if node.value.strict_equals(raw_env, &target)? {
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
        self.free_list.clear();
        self.head = None;
        self.tail = None;
        self.len = 0;
    }

    #[napi]
    pub fn slice<'env>(
        &self,
        env: &'env Env,
        from_index: i64,
        to_index: i64,
    ) -> Result<Vec<Unknown<'env>>> {
        let len = self.len as i64;
        if from_index < 0 || to_index > len || from_index > to_index {
            return Err(invalid_index_range_error());
        }
        let mut out = Vec::with_capacity((to_index - from_index) as usize);
        if from_index < to_index {
            let mut curr = self.node_at(from_index as usize);
            for _ in from_index..to_index {
                let Some(slot) = curr else {
                    break;
                };
                let node = self.node_ref(slot);
                out.push(node.value.to_unknown(env)?);
                curr = node.next;
            }
        }
        Ok(out)
    }

    #[napi(js_name = "toArray")]
    pub fn to_array<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        let mut out = Vec::with_capacity(self.len);
        let mut curr = self.head;
        while let Some(slot) = curr {
            let node = self.node_ref(slot);
            out.push(node.value.to_unknown(env)?);
            curr = node.next;
        }
        Ok(out)
    }

    #[napi(js_name = "reverseToArray")]
    pub fn reverse_to_array<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        let mut out = Vec::with_capacity(self.len);
        let mut curr = self.tail;
        while let Some(slot) = curr {
            let node = self.node_ref(slot);
            out.push(node.value.to_unknown(env)?);
            curr = node.prev;
        }
        Ok(out)
    }
}
