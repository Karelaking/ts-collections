//! O(1) object identity mapping using a JS `WeakMap` held inside a `napi_ref`.
//!
//! Assigning monotonic IDs in a `WeakMap` never mutates user objects (works on
//! frozen and null-prototype objects), never leaks memory, and gives O(1) hash
//! lookups in Rust for arbitrary object/array/function/Date keys.

use std::ffi::CString;
use std::ptr;
use std::rc::Rc;

use napi::{sys, Result};

use crate::error::check_napi;
use crate::value::RefInner;
use crate::value::StoredValue;

pub struct ObjectIdTable {
    weak_map: Option<Rc<RefInner>>,
    next_id: u64,
}

impl Default for ObjectIdTable {
    fn default() -> Self {
        Self::new()
    }
}

impl ObjectIdTable {
    pub fn new() -> Self {
        Self {
            weak_map: None,
            next_id: 1,
        }
    }

    pub fn clear(&mut self) {
        self.weak_map = None;
        self.next_id = 1;
    }

    fn ensure_weak_map(&mut self, env: sys::napi_env) -> Result<sys::napi_value> {
        if let Some(ref inner) = self.weak_map {
            return inner.get_raw(env);
        }

        let mut global: sys::napi_value = ptr::null_mut();
        check_napi(unsafe { sys::napi_get_global(env, &mut global) }, "get global")?;

        let name = CString::new("WeakMap").unwrap();
        let mut ctor: sys::napi_value = ptr::null_mut();
        check_napi(
            unsafe { sys::napi_get_named_property(env, global, name.as_ptr(), &mut ctor) },
            "get WeakMap",
        )?;

        let mut instance: sys::napi_value = ptr::null_mut();
        check_napi(
            unsafe { sys::napi_new_instance(env, ctor, 0, ptr::null(), &mut instance) },
            "new WeakMap",
        )?;

        let stored = StoredValue::from_raw(env, instance)?;
        if let StoredValue::Ref(inner) = stored {
            self.weak_map = Some(inner);
        }
        Ok(instance)
    }

    /// Looks up an existing ID for a non-symbol object without allocating one.
    pub fn get_id(&self, env: sys::napi_env, obj: sys::napi_value) -> Result<Option<u64>> {
        let Some(ref inner) = self.weak_map else {
            return Ok(None);
        };
        let wm = inner.get_raw(env)?;
        let get_name = CString::new("get").unwrap();
        let mut get_fn: sys::napi_value = ptr::null_mut();
        check_napi(
            unsafe { sys::napi_get_named_property(env, wm, get_name.as_ptr(), &mut get_fn) },
            "WeakMap.get prop",
        )?;

        let args = [obj];
        let mut result: sys::napi_value = ptr::null_mut();
        let status = unsafe { sys::napi_call_function(env, wm, get_fn, 1, args.as_ptr(), &mut result) };
        if status != sys::Status::napi_ok {
            // Clear pending exception (e.g. non-weak-referable symbol).
            let mut exc: sys::napi_value = ptr::null_mut();
            unsafe {
                let _ = sys::napi_get_and_clear_last_exception(env, &mut exc);
            }
            return Ok(None);
        }

        let mut vtype = sys::ValueType::napi_undefined;
        check_napi(unsafe { sys::napi_typeof(env, result, &mut vtype) }, "WeakMap.get typeof")?;
        if vtype == sys::ValueType::napi_number {
            let mut num = 0.0f64;
            check_napi(
                unsafe { sys::napi_get_value_double(env, result, &mut num) },
                "WeakMap.get number",
            )?;
            Ok(Some(num as u64))
        } else {
            Ok(None)
        }
    }

    /// Returns an existing ID or assigns a fresh one. Returns `None` if `WeakMap`
    /// rejects the key (e.g. registered symbols like `Symbol.for()`).
    pub fn get_or_insert_id(&mut self, env: sys::napi_env, obj: sys::napi_value) -> Result<Option<u64>> {
        if let Some(id) = self.get_id(env, obj)? {
            return Ok(Some(id));
        }

        let wm = self.ensure_weak_map(env)?;
        let set_name = CString::new("set").unwrap();
        let mut set_fn: sys::napi_value = ptr::null_mut();
        check_napi(
            unsafe { sys::napi_get_named_property(env, wm, set_name.as_ptr(), &mut set_fn) },
            "WeakMap.set prop",
        )?;

        let id = self.next_id;
        let mut js_id: sys::napi_value = ptr::null_mut();
        check_napi(
            unsafe { sys::napi_create_double(env, id as f64, &mut js_id) },
            "create object id number",
        )?;

        let args = [obj, js_id];
        let mut ignored: sys::napi_value = ptr::null_mut();
        let status = unsafe { sys::napi_call_function(env, wm, set_fn, 2, args.as_ptr(), &mut ignored) };
        if status != sys::Status::napi_ok {
            let mut exc: sys::napi_value = ptr::null_mut();
            unsafe {
                let _ = sys::napi_get_and_clear_last_exception(env, &mut exc);
            }
            return Ok(None);
        }

        self.next_id += 1;
        Ok(Some(id))
    }
}
