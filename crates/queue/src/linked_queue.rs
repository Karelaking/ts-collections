//! Native FIFO singly-linked queue backed by a safe Rust arena.

use napi::bindgen_prelude::Unknown;
use napi::{Env, Result};
use napi_derive::napi;
use ts_collections_core::StoredValue;

struct Node {
    value: StoredValue,
    next: Option<usize>,
}

#[napi]
pub struct NativeLinkedQueue {
    nodes: Vec<Option<Node>>,
    free_slots: Vec<usize>,
    head: Option<usize>,
    tail: Option<usize>,
    len: usize,
}

impl Default for NativeLinkedQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeLinkedQueue {
    fn alloc(&mut self, value: StoredValue) -> usize {
        let node = Node { value, next: None };
        if let Some(slot) = self.free_slots.pop() {
            self.nodes[slot] = Some(node);
            slot
        } else {
            let slot = self.nodes.len();
            self.nodes.push(Some(node));
            slot
        }
    }

    fn take(&mut self, slot: usize) -> Node {
        self.free_slots.push(slot);
        self.nodes[slot].take().expect("queue arena corruption")
    }
}

#[napi]
impl NativeLinkedQueue {
    #[napi(constructor)]
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            free_slots: Vec::new(),
            head: None,
            tail: None,
            len: 0,
        }
    }

    #[napi]
    pub fn offer(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let val = StoredValue::from_unknown(&env, &element)?;
        let slot = self.alloc(val);
        match self.tail {
            Some(t) => {
                self.nodes[t].as_mut().expect("valid tail").next = Some(slot);
            }
            None => self.head = Some(slot),
        }
        self.tail = Some(slot);
        self.len += 1;
        Ok(true)
    }

    #[napi]
    pub fn poll<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        let Some(head_slot) = self.head else {
            return StoredValue::Undefined.to_unknown(env);
        };
        let node = self.take(head_slot);
        self.head = node.next;
        if self.head.is_none() {
            self.tail = None;
        }
        self.len -= 1;
        node.value.to_unknown(env)
    }

    #[napi]
    pub fn peek<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.head {
            Some(h) => self.nodes[h]
                .as_ref()
                .expect("valid head")
                .value
                .to_unknown(env),
            None => StoredValue::Undefined.to_unknown(env),
        }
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
    }

    #[napi]
    pub fn contains(&self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let target = StoredValue::from_unknown(&env, &element)?;
        let raw_env = env.raw();
        let mut curr = self.head;
        while let Some(slot) = curr {
            let node = self.nodes[slot].as_ref().expect("valid node");
            if node.value.strict_equals(raw_env, &target)? {
                return Ok(true);
            }
            curr = node.next;
        }
        Ok(false)
    }

    #[napi]
    pub fn remove(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let target = StoredValue::from_unknown(&env, &element)?;
        let raw_env = env.raw();
        let Some(head_slot) = self.head else {
            return Ok(false);
        };
        if self.nodes[head_slot]
            .as_ref()
            .expect("valid head")
            .value
            .strict_equals(raw_env, &target)?
        {
            let node = self.take(head_slot);
            self.head = node.next;
            if self.head.is_none() {
                self.tail = None;
            }
            self.len -= 1;
            return Ok(true);
        }

        let mut prev_slot = head_slot;
        while let Some(next_slot) = self.nodes[prev_slot].as_ref().expect("valid node").next {
            if self.nodes[next_slot]
                .as_ref()
                .expect("valid node")
                .value
                .strict_equals(raw_env, &target)?
            {
                let removed = self.take(next_slot);
                self.nodes[prev_slot].as_mut().expect("valid node").next = removed.next;
                if removed.next.is_none() {
                    self.tail = Some(prev_slot);
                }
                self.len -= 1;
                return Ok(true);
            }
            prev_slot = next_slot;
        }
        Ok(false)
    }

    #[napi(js_name = "toArray")]
    pub fn to_array<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        let mut out = Vec::with_capacity(self.len);
        let mut curr = self.head;
        while let Some(slot) = curr {
            let node = self.nodes[slot].as_ref().expect("valid node");
            out.push(node.value.to_unknown(env)?);
            curr = node.next;
        }
        Ok(out)
    }
}
