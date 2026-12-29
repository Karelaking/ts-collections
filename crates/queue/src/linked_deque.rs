//! Native doubly-linked deque backed by a safe Rust arena with O(1) end ops.

use napi::bindgen_prelude::Unknown;
use napi::{Env, Result};
use napi_derive::napi;
use ts_collections_core::{collection_empty_error, StoredValue};

struct Node {
    value: StoredValue,
    prev: Option<usize>,
    next: Option<usize>,
}

#[napi]
pub struct NativeLinkedDeque {
    nodes: Vec<Option<Node>>,
    free_slots: Vec<usize>,
    head: Option<usize>,
    tail: Option<usize>,
    len: usize,
}

impl Default for NativeLinkedDeque {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeLinkedDeque {
    fn alloc(&mut self, node: Node) -> usize {
        if let Some(slot) = self.free_slots.pop() {
            self.nodes[slot] = Some(node);
            slot
        } else {
            let slot = self.nodes.len();
            self.nodes.push(Some(node));
            slot
        }
    }

    fn unlink(&mut self, slot: usize) -> StoredValue {
        self.free_slots.push(slot);
        let node = self.nodes[slot].take().expect("deque arena corruption");
        match node.prev {
            Some(p) => self.nodes[p].as_mut().expect("valid prev").next = node.next,
            None => self.head = node.next,
        }
        match node.next {
            Some(n) => self.nodes[n].as_mut().expect("valid next").prev = node.prev,
            None => self.tail = node.prev,
        }
        self.len -= 1;
        node.value
    }
}

#[napi]
impl NativeLinkedDeque {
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

    #[napi(js_name = "addFirst")]
    pub fn add_first(&mut self, env: Env, element: Unknown<'_>) -> Result<()> {
        let val = StoredValue::from_unknown(&env, &element)?;
        let old_head = self.head;
        let slot = self.alloc(Node {
            value: val,
            prev: None,
            next: old_head,
        });
        match old_head {
            Some(h) => self.nodes[h].as_mut().expect("valid head").prev = Some(slot),
            None => self.tail = Some(slot),
        }
        self.head = Some(slot);
        self.len += 1;
        Ok(())
    }

    #[napi(js_name = "addLast")]
    pub fn add_last(&mut self, env: Env, element: Unknown<'_>) -> Result<()> {
        let val = StoredValue::from_unknown(&env, &element)?;
        let old_tail = self.tail;
        let slot = self.alloc(Node {
            value: val,
            prev: old_tail,
            next: None,
        });
        match old_tail {
            Some(t) => self.nodes[t].as_mut().expect("valid tail").next = Some(slot),
            None => self.head = Some(slot),
        }
        self.tail = Some(slot);
        self.len += 1;
        Ok(())
    }

    #[napi(js_name = "removeFirst")]
    pub fn remove_first<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        let Some(head) = self.head else {
            return Err(collection_empty_error("List is empty"));
        };
        self.unlink(head).to_unknown(env)
    }

    #[napi(js_name = "removeLast")]
    pub fn remove_last<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        let Some(tail) = self.tail else {
            return Err(collection_empty_error("List is empty"));
        };
        self.unlink(tail).to_unknown(env)
    }

    #[napi(js_name = "pollFirst")]
    pub fn poll_first<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.head {
            Some(head) => self.unlink(head).to_unknown(env),
            None => StoredValue::Undefined.to_unknown(env),
        }
    }

    #[napi(js_name = "pollLast")]
    pub fn poll_last<'env>(&mut self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.tail {
            Some(tail) => self.unlink(tail).to_unknown(env),
            None => StoredValue::Undefined.to_unknown(env),
        }
    }

    #[napi(js_name = "getFirst")]
    pub fn get_first<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.head {
            Some(head) => self.nodes[head]
                .as_ref()
                .expect("valid head")
                .value
                .to_unknown(env),
            None => Err(collection_empty_error("List is empty")),
        }
    }

    #[napi(js_name = "getLast")]
    pub fn get_last<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.tail {
            Some(tail) => self.nodes[tail]
                .as_ref()
                .expect("valid tail")
                .value
                .to_unknown(env),
            None => Err(collection_empty_error("List is empty")),
        }
    }

    #[napi(js_name = "peekFirst")]
    pub fn peek_first<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.head {
            Some(head) => self.nodes[head]
                .as_ref()
                .expect("valid head")
                .value
                .to_unknown(env),
            None => StoredValue::Undefined.to_unknown(env),
        }
    }

    #[napi(js_name = "peekLast")]
    pub fn peek_last<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        match self.tail {
            Some(tail) => self.nodes[tail]
                .as_ref()
                .expect("valid tail")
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
        let mut curr = self.head;
        while let Some(slot) = curr {
            let node = self.nodes[slot].as_ref().expect("valid node");
            if node.value.strict_equals(raw_env, &target)? {
                self.unlink(slot);
                return Ok(true);
            }
            curr = node.next;
        }
        Ok(false)
    }

    #[napi(js_name = "removeLastOccurrence")]
    pub fn remove_last_occurrence(&mut self, env: Env, element: Unknown<'_>) -> Result<bool> {
        let target = StoredValue::from_unknown(&env, &element)?;
        let raw_env = env.raw();
        let mut curr = self.tail;
        while let Some(slot) = curr {
            let node = self.nodes[slot].as_ref().expect("valid node");
            if node.value.strict_equals(raw_env, &target)? {
                self.unlink(slot);
                return Ok(true);
            }
            curr = node.prev;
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

    #[napi(js_name = "descendingToArray")]
    pub fn descending_to_array<'env>(&self, env: &'env Env) -> Result<Vec<Unknown<'env>>> {
        let mut out = Vec::with_capacity(self.len);
        let mut curr = self.tail;
        while let Some(slot) = curr {
            let node = self.nodes[slot].as_ref().expect("valid node");
            out.push(node.value.to_unknown(env)?);
            curr = node.prev;
        }
        Ok(out)
    }
}
