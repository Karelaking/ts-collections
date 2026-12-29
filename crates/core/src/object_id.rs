//! O(1) object identity mapping using a cached JS `WeakMap` and cached
//! `get`/`set` method `napi_ref`s (eliminating `CString` + property lookups on
//! every object key access).

use std::ffi::CString;
use std::ptr;
use std::rc::Rc;

use napi::{sys, Result};

use crate::error::check_napi;
use crate::value::RefInner;

struct CachedWeakMap {
    wm: Rc<RefInner>,
    get_fn: Rc<RefInner>,
    set_fn: Rc<RefInner>,
}

pub struct ObjectIdTable {
    cache: Option<CachedWeakMap>,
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
            cache: None,
            next_id: 1,
        }
    }

    pub fn clear(&mut self) {
        self.cache = None;
        self.next_id = 1;
    }

    fn ensure_cache(&mut self, env: sys::napi_env) -> Result<&CachedWeakMap> {
        if self.cache.is_none() {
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

            let get_name = CString::new("get").unwrap();
            let mut get_fn: sys::napi_value = ptr::null_mut();
            check_napi(
                unsafe { sys::napi_get_named_property(env, instance, get_name.as_ptr(), &mut get_fn) },
                "WeakMap.get prop",
            )?;

            let set_name = CString::new("set").unwrap();
            let mut set_fn: sys::napi_value = ptr::null_mut();
            check_napi(
                unsafe { sys::napi_get_named_property(env, instance, set_name.as_ptr(), &mut set_fn) },
                "WeakMap.set prop",
            )?;

            self.cache = Some(CachedWeakMap {
                wm: Rc::new(RefInner::new(env, instance, false)?),
                get_fn: Rc::new(RefInner::new(env, get_fn, false)?),
                set_fn: Rc::new(RefInner::new(env, set_fn, false)?),
            });
        }
        Ok(self.cache.as_ref().expect("just initialized"))
    }

    /// Looks up an existing ID for a non-symbol object without allocating one.
    #[inline]
    pub fn get_id(&self, env: sys::napi_env, obj: sys::napi_value) -> Result<Option<u64>> {
        let Some(ref cache) = self.cache else {
            return Ok(None);
        };
        let wm = cache.wm.get_raw(env)?;
        let get_fn = cache.get_fn.get_raw(env)?;

        let args = [obj];
        let mut result: sys::napi_value = ptr::null_mut();
        let status = unsafe { sys::napi_call_function(env, wm, get_fn, 1, args.as_ptr(), &mut result) };
        if status != sys::Status::napi_ok {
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

        let id = self.next_id;
        let cache = self.ensure_cache(env)?;
        let wm = cache.wm.get_raw(env)?;
        let set_fn = cache.set_fn.get_raw(env)?;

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
