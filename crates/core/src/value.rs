//! Lossless, compact JavaScript value storage for NAPI-RS collections.
//!
//! Layout notes (64-bit platforms):
//! - `BigIntValue` is boxed (`Box<BigIntValue>`, 8 bytes) and UTF-16 strings use
//!   `Box<[u16]>` (16 bytes), shrinking `StoredValue` from 40 bytes to 24 bytes.
//! - Short strings (<= 128 UTF-16 code units) are read in a single N-API call
//!   via a stack buffer.
//! - `env_alive_flag` uses a single-slot thread-local cache to avoid `HashMap`
//!   lookups on the hot path.

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::ffi::c_void;
use std::hash::{Hash, Hasher};
use std::ptr;
use std::rc::Rc;

use napi::bindgen_prelude::Unknown;
use napi::{sys, Env, Error, JsValue, Result, Status};
use rustc_hash::FxHashMap;

use crate::error::check_napi;

const CANONICAL_NAN_BITS: u64 = 0x7ff8_0000_0000_0000;
const SHORT_STRING_BUF_LEN: usize = 128;

thread_local! {
    static LAST_ENV_FLAG: RefCell<Option<(usize, Rc<Cell<bool>>)>> = const { RefCell::new(None) };
    static ENV_ALIVE_FLAGS: RefCell<FxHashMap<usize, Rc<Cell<bool>>>> = RefCell::new(FxHashMap::default());
}

unsafe extern "C" fn env_cleanup_cb(arg: *mut c_void) {
    let flag_ptr = arg as *const Cell<bool>;
    let flag = Rc::from_raw(flag_ptr);
    flag.set(false);
}

/// Returns a shared flag that becomes `false` when `env` begins tearing down.
pub fn env_alive_flag(env: sys::napi_env) -> Rc<Cell<bool>> {
    let key = env as usize;
    if let Some(flag) = LAST_ENV_FLAG.with(|slot| {
        if let Some((last_key, ref flag)) = *slot.borrow() {
            if last_key == key && flag.get() {
                return Some(Rc::clone(flag));
            }
        }
        None
    }) {
        return flag;
    }

    let flag = ENV_ALIVE_FLAGS.with(|map| {
        let mut map = map.borrow_mut();
        if let Some(existing) = map.get(&key) {
            if existing.get() {
                return Rc::clone(existing);
            }
        }
        let flag = Rc::new(Cell::new(true));
        let hook_arg = Rc::into_raw(Rc::clone(&flag)) as *mut c_void;
        let status = unsafe { sys::napi_add_env_cleanup_hook(env, Some(env_cleanup_cb), hook_arg) };
        if status != sys::Status::napi_ok {
            unsafe {
                drop(Rc::from_raw(hook_arg as *const Cell<bool>));
            }
        }
        map.insert(key, Rc::clone(&flag));
        flag
    });

    LAST_ENV_FLAG.with(|slot| {
        *slot.borrow_mut() = Some((key, Rc::clone(&flag)));
    });
    flag
}

/// Canonical arbitrary-precision JS `bigint` stored purely in Rust.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BigIntValue {
    /// `0` for non-negative (including zero), `1` for negative.
    pub sign_bit: i32,
    /// Little-endian 64-bit magnitude limbs with no trailing zero words.
    pub words: Vec<u64>,
}

impl BigIntValue {
    pub fn new(mut sign_bit: i32, mut words: Vec<u64>) -> Self {
        while words.last() == Some(&0) {
            words.pop();
        }
        if words.is_empty() {
            sign_bit = 0;
        } else if sign_bit != 0 {
            sign_bit = 1;
        }
        Self { sign_bit, words }
    }

    pub fn from_raw(env: sys::napi_env, value: sys::napi_value) -> Result<Self> {
        let mut word_count: usize = 0;
        let status = unsafe {
            sys::napi_get_value_bigint_words(
                env,
                value,
                ptr::null_mut(),
                &mut word_count,
                ptr::null_mut(),
            )
        };
        check_napi(status, "bigint word count")?;

        let mut sign_bit: i32 = 0;
        let mut words = vec![0u64; word_count];
        let status = unsafe {
            sys::napi_get_value_bigint_words(
                env,
                value,
                &mut sign_bit,
                &mut word_count,
                words.as_mut_ptr(),
            )
        };
        check_napi(status, "bigint words")?;
        words.truncate(word_count);
        Ok(Self::new(sign_bit, words))
    }

    pub fn to_raw(&self, env: sys::napi_env) -> Result<sys::napi_value> {
        let mut out: sys::napi_value = ptr::null_mut();
        let status = unsafe {
            sys::napi_create_bigint_words(
                env,
                self.sign_bit,
                self.words.len(),
                self.words.as_ptr(),
                &mut out,
            )
        };
        check_napi(status, "create bigint")?;
        Ok(out)
    }

    fn cmp_magnitude(&self, other: &Self) -> Ordering {
        self.words.len().cmp(&other.words.len()).then_with(|| {
            for (a, b) in self.words.iter().rev().zip(other.words.iter().rev()) {
                let ord = a.cmp(b);
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            Ordering::Equal
        })
    }
}

impl Ord for BigIntValue {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.sign_bit, other.sign_bit) {
            (1, 0) => Ordering::Less,
            (0, 1) => Ordering::Greater,
            (0, 0) => self.cmp_magnitude(other),
            _ => other.cmp_magnitude(self),
        }
    }
}

impl PartialOrd for BigIntValue {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Strong N-API reference wrapper shared via `Rc` so cloning a `StoredValue`
/// never allocates extra N-API references.
pub struct RefInner {
    env: sys::napi_env,
    raw: sys::napi_ref,
    alive: Rc<Cell<bool>>,
    is_symbol: bool,
}

impl RefInner {
    pub fn new(env: sys::napi_env, value: sys::napi_value, is_symbol: bool) -> Result<Self> {
        let mut raw: sys::napi_ref = ptr::null_mut();
        let status = unsafe { sys::napi_create_reference(env, value, 1, &mut raw) };
        check_napi(status, "create napi_ref")?;
        Ok(Self {
            env,
            raw,
            alive: env_alive_flag(env),
            is_symbol,
        })
    }

    #[inline]
    pub fn get_raw(&self, env: sys::napi_env) -> Result<sys::napi_value> {
        let mut out: sys::napi_value = ptr::null_mut();
        let status = unsafe { sys::napi_get_reference_value(env, self.raw, &mut out) };
        check_napi(status, "get napi_ref value")?;
        Ok(out)
    }

    #[inline]
    pub fn is_symbol(&self) -> bool {
        self.is_symbol
    }
}

impl Drop for RefInner {
    fn drop(&mut self) {
        if self.alive.get() && !self.raw.is_null() {
            unsafe {
                let _ = sys::napi_delete_reference(self.env, self.raw);
            }
            self.raw = ptr::null_mut();
        }
    }
}

/// Canonical hashable key for JavaScript primitive values using `SameValueZero`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PrimitiveKey {
    Undefined,
    Null,
    Boolean(bool),
    /// Canonical IEEE-754 bits (`-0.0` normalized to `+0.0`, all `NaN`s normalized).
    Number(u64),
    /// Lossless UTF-16 code units shared via `Rc` for zero-alloc key cloning.
    String(Rc<[u16]>),
    BigInt(Rc<BigIntValue>),
}

/// Canonicalize an `f64` for `SameValueZero` equality and hashing.
#[inline]
pub fn canonical_number_bits(n: f64) -> u64 {
    if n.is_nan() {
        CANONICAL_NAN_BITS
    } else if n == 0.0 {
        0.0f64.to_bits()
    } else {
        n.to_bits()
    }
}

/// Any JavaScript value stored in a native collection (24 bytes on 64-bit targets).
#[derive(Clone)]
pub enum StoredValue {
    Undefined,
    Null,
    Boolean(bool),
    Number(f64),
    /// Lossless UTF-16 code units matching JS string equality and `<`/`>` ordering.
    String(Rc<[u16]>),
    BigInt(Rc<BigIntValue>),
    Ref(Rc<RefInner>),
}

impl StoredValue {
    /// Captures a JS value from a NAPI-RS `Unknown` wrapper.
    #[inline]
    pub fn from_unknown(env: &Env, value: &Unknown<'_>) -> Result<Self> {
        Self::from_raw(env.raw(), value.raw())
    }

    /// Captures a JS value from a raw `napi_value`.
    pub fn from_raw(env: sys::napi_env, value: sys::napi_value) -> Result<Self> {
        let mut value_type = sys::ValueType::napi_undefined;
        let status = unsafe { sys::napi_typeof(env, value, &mut value_type) };
        check_napi(status, "typeof")?;

        match value_type {
            sys::ValueType::napi_undefined => Ok(Self::Undefined),
            sys::ValueType::napi_null => Ok(Self::Null),
            sys::ValueType::napi_boolean => {
                let mut b = false;
                let status = unsafe { sys::napi_get_value_bool(env, value, &mut b) };
                check_napi(status, "get bool")?;
                Ok(Self::Boolean(b))
            }
            sys::ValueType::napi_number => {
                let mut n = 0.0f64;
                let status = unsafe { sys::napi_get_value_double(env, value, &mut n) };
                check_napi(status, "get double")?;
                Ok(Self::Number(n))
            }
            sys::ValueType::napi_string => {
                let mut stack_buf = [0u16; SHORT_STRING_BUF_LEN];
                let mut written: usize = 0;
                let status = unsafe {
                    sys::napi_get_value_string_utf16(
                        env,
                        value,
                        stack_buf.as_mut_ptr(),
                        SHORT_STRING_BUF_LEN,
                        &mut written,
                    )
                };
                check_napi(status, "string utf16 short read")?;
                if written < SHORT_STRING_BUF_LEN - 1 {
                    return Ok(Self::String(Rc::from(&stack_buf[..written])));
                }
                // Fallback for strings that may have been truncated by the stack buffer.
                let mut len: usize = 0;
                let status = unsafe {
                    sys::napi_get_value_string_utf16(env, value, ptr::null_mut(), 0, &mut len)
                };
                check_napi(status, "string utf16 length")?;
                let mut buf = vec![0u16; len + 1];
                let status = unsafe {
                    sys::napi_get_value_string_utf16(
                        env,
                        value,
                        buf.as_mut_ptr(),
                        len + 1,
                        &mut len,
                    )
                };
                check_napi(status, "string utf16 copy")?;
                buf.truncate(len);
                Ok(Self::String(Rc::from(buf)))
            }
            sys::ValueType::napi_bigint => {
                Ok(Self::BigInt(Rc::new(BigIntValue::from_raw(env, value)?)))
            }
            sys::ValueType::napi_symbol => {
                Ok(Self::Ref(Rc::new(RefInner::new(env, value, true)?)))
            }
            _ => Ok(Self::Ref(Rc::new(RefInner::new(env, value, false)?))),
        }
    }

    /// Converts this stored value back into a raw `napi_value`.
    #[inline]
    pub fn to_raw(&self, env: sys::napi_env) -> Result<sys::napi_value> {
        let mut out: sys::napi_value = ptr::null_mut();
        match self {
            Self::Undefined => {
                let status = unsafe { sys::napi_get_undefined(env, &mut out) };
                check_napi(status, "get undefined")?;
                Ok(out)
            }
            Self::Null => {
                let status = unsafe { sys::napi_get_null(env, &mut out) };
                check_napi(status, "get null")?;
                Ok(out)
            }
            Self::Boolean(b) => {
                let status = unsafe { sys::napi_get_boolean(env, *b, &mut out) };
                check_napi(status, "get boolean")?;
                Ok(out)
            }
            Self::Number(n) => {
                let status = unsafe { sys::napi_create_double(env, *n, &mut out) };
                check_napi(status, "create double")?;
                Ok(out)
            }
            Self::String(units) => {
                let status = unsafe {
                    sys::napi_create_string_utf16(
                        env,
                        units.as_ptr(),
                        units.len() as isize,
                        &mut out,
                    )
                };
                check_napi(status, "create utf16 string")?;
                Ok(out)
            }
            Self::BigInt(bi) => bi.to_raw(env),
            Self::Ref(inner) => inner.get_raw(env),
        }
    }

    /// Converts this stored value back into a NAPI-RS `Unknown<'env>`.
    #[inline]
    pub fn to_unknown<'env>(&self, env: &'env Env) -> Result<Unknown<'env>> {
        let raw = self.to_raw(env.raw())?;
        Ok(unsafe { Unknown::from_raw_unchecked(env.raw(), raw) })
    }

    /// Returns a `PrimitiveKey` if this value is a primitive (`Rc::clone` — zero heap alloc).
    #[inline]
    pub fn as_primitive_key(&self) -> Option<PrimitiveKey> {
        match self {
            Self::Undefined => Some(PrimitiveKey::Undefined),
            Self::Null => Some(PrimitiveKey::Null),
            Self::Boolean(b) => Some(PrimitiveKey::Boolean(*b)),
            Self::Number(n) => Some(PrimitiveKey::Number(canonical_number_bits(*n))),
            Self::String(s) => Some(PrimitiveKey::String(Rc::clone(s))),
            Self::BigInt(bi) => Some(PrimitiveKey::BigInt(Rc::clone(bi))),
            Self::Ref(_) => None,
        }
    }

    /// Reads a JS value into a `PrimitiveKey` without allocating a `napi_ref` for
    /// non-primitives (returns `Ok(None)` for objects, functions, and symbols).
    #[inline]
    pub fn try_primitive_key_from_raw(
        env: sys::napi_env,
        value: sys::napi_value,
    ) -> Result<Option<PrimitiveKey>> {
        let mut value_type = sys::ValueType::napi_undefined;
        check_napi(unsafe { sys::napi_typeof(env, value, &mut value_type) }, "typeof")?;
        match value_type {
            sys::ValueType::napi_undefined => Ok(Some(PrimitiveKey::Undefined)),
            sys::ValueType::napi_null => Ok(Some(PrimitiveKey::Null)),
            sys::ValueType::napi_boolean => {
                let mut b = false;
                check_napi(unsafe { sys::napi_get_value_bool(env, value, &mut b) }, "get bool")?;
                Ok(Some(PrimitiveKey::Boolean(b)))
            }
            sys::ValueType::napi_number => {
                let mut n = 0.0f64;
                check_napi(unsafe { sys::napi_get_value_double(env, value, &mut n) }, "get double")?;
                Ok(Some(PrimitiveKey::Number(canonical_number_bits(n))))
            }
            sys::ValueType::napi_string => {
                let mut stack_buf = [0u16; SHORT_STRING_BUF_LEN];
                let mut written: usize = 0;
                check_napi(
                    unsafe {
                        sys::napi_get_value_string_utf16(
                            env,
                            value,
                            stack_buf.as_mut_ptr(),
                            SHORT_STRING_BUF_LEN,
                            &mut written,
                        )
                    },
                    "string utf16 short read",
                )?;
                if written < SHORT_STRING_BUF_LEN - 1 {
                    return Ok(Some(PrimitiveKey::String(Rc::from(&stack_buf[..written]))));
                }
                let mut len: usize = 0;
                check_napi(
                    unsafe { sys::napi_get_value_string_utf16(env, value, ptr::null_mut(), 0, &mut len) },
                    "string utf16 length",
                )?;
                let mut buf = vec![0u16; len + 1];
                check_napi(
                    unsafe {
                        sys::napi_get_value_string_utf16(env, value, buf.as_mut_ptr(), len + 1, &mut len)
                    },
                    "string utf16 copy",
                )?;
                buf.truncate(len);
                Ok(Some(PrimitiveKey::String(Rc::from(buf))))
            }
            sys::ValueType::napi_bigint => {
                Ok(Some(PrimitiveKey::BigInt(Rc::new(BigIntValue::from_raw(env, value)?))))
            }
            _ => Ok(None),
        }
    }

    /// Strict JS equality (`===`) against an unreferenced raw `napi_value`
    /// without allocating a temporary `napi_ref`.
    #[inline]
    pub fn strict_equals_raw(&self, env: sys::napi_env, other: sys::napi_value) -> Result<bool> {
        match self {
            Self::Ref(inner) => {
                let self_raw = inner.get_raw(env)?;
                raw_strict_equals(env, self_raw, other)
            }
            _ => {
                let self_raw = self.to_raw(env)?;
                raw_strict_equals(env, self_raw, other)
            }
        }
    }

    /// Returns the runtime JS type description matching `AbstractCollection.getTypeString`.
    pub fn type_string(env: sys::napi_env, value: sys::napi_value) -> Result<&'static str> {
        let mut value_type = sys::ValueType::napi_undefined;
        check_napi(unsafe { sys::napi_typeof(env, value, &mut value_type) }, "typeof")?;
        match value_type {
            sys::ValueType::napi_undefined => Ok("undefined"),
            sys::ValueType::napi_null => Ok("null"),
            sys::ValueType::napi_boolean => Ok("boolean"),
            sys::ValueType::napi_number => Ok("number"),
            sys::ValueType::napi_string => Ok("string"),
            sys::ValueType::napi_symbol => Ok("symbol"),
            sys::ValueType::napi_function => Ok("function"),
            sys::ValueType::napi_bigint => Ok("bigint"),
            _ => {
                let mut is_array = false;
                check_napi(unsafe { sys::napi_is_array(env, value, &mut is_array) }, "is_array")?;
                if is_array {
                    Ok("array")
                } else {
                    Ok("object")
                }
            }
        }
    }

    /// Returns `Some(timestamp_ms)` if this value is a JS `Date` instance.
    pub fn as_date_time(&self, env: sys::napi_env) -> Result<Option<f64>> {
        let Self::Ref(inner) = self else {
            return Ok(None);
        };
        if inner.is_symbol() {
            return Ok(None);
        }
        let raw = inner.get_raw(env)?;
        let mut is_date = false;
        let status = unsafe { sys::napi_is_date(env, raw, &mut is_date) };
        check_napi(status, "is_date")?;
        if !is_date {
            return Ok(None);
        }
        let mut time = 0.0f64;
        let status = unsafe { sys::napi_get_date_value(env, raw, &mut time) };
        check_napi(status, "get_date_value")?;
        Ok(Some(time))
    }

    /// JavaScript strict equality (`===`).
    #[inline]
    pub fn strict_equals(&self, env: sys::napi_env, other: &Self) -> Result<bool> {
        match (self, other) {
            (Self::Undefined, Self::Undefined) | (Self::Null, Self::Null) => Ok(true),
            (Self::Boolean(a), Self::Boolean(b)) => Ok(a == b),
            (Self::Number(a), Self::Number(b)) => Ok(a == b),
            (Self::String(a), Self::String(b)) => Ok(a == b),
            (Self::BigInt(a), Self::BigInt(b)) => Ok(a == b),
            (Self::Ref(a), Self::Ref(b)) => {
                if Rc::ptr_eq(a, b) {
                    return Ok(true);
                }
                let ra = a.get_raw(env)?;
                let rb = b.get_raw(env)?;
                raw_strict_equals(env, ra, rb)
            }
            _ => Ok(false),
        }
    }

    /// JavaScript `SameValueZero` equality (used by `Map` keys and `Set` elements).
    #[inline]
    pub fn same_value_zero(&self, env: sys::napi_env, other: &Self) -> Result<bool> {
        match (self, other) {
            (Self::Number(a), Self::Number(b)) => {
                Ok(canonical_number_bits(*a) == canonical_number_bits(*b))
            }
            _ => self.strict_equals(env, other),
        }
    }
}

/// Calls `napi_strict_equals` on two raw values.
#[inline]
pub fn raw_strict_equals(
    env: sys::napi_env,
    a: sys::napi_value,
    b: sys::napi_value,
) -> Result<bool> {
    let mut eq = false;
    let status = unsafe { sys::napi_strict_equals(env, a, b, &mut eq) };
    if status != sys::Status::napi_ok {
        return Err(Error::new(
            Status::from(status),
            "N-API call failed during strict_equals",
        ));
    }
    Ok(eq)
}

/// Builds a JS 2-tuple `[key, value]` directly without allocating an intermediate Rust `Vec`.
#[inline]
pub fn create_js_tuple2<'env>(
    env: &'env Env,
    first: &StoredValue,
    second: &StoredValue,
) -> Result<Unknown<'env>> {
    let raw_env = env.raw();
    let mut arr: sys::napi_value = ptr::null_mut();
    check_napi(
        unsafe { sys::napi_create_array_with_length(raw_env, 2, &mut arr) },
        "create tuple2 array",
    )?;
    let r0 = first.to_raw(raw_env)?;
    let r1 = second.to_raw(raw_env)?;
    check_napi(unsafe { sys::napi_set_element(raw_env, arr, 0, r0) }, "set tuple2[0]")?;
    check_napi(unsafe { sys::napi_set_element(raw_env, arr, 1, r1) }, "set tuple2[1]")?;
    Ok(unsafe { Unknown::from_raw_unchecked(raw_env, arr) })
}

/// Computes a JS `SameValueZero` hash for any `PrimitiveKey`.
pub fn hash_primitive(key: &PrimitiveKey) -> u64 {
    let mut hasher = rustc_hash::FxHasher::default();
    key.hash(&mut hasher);
    hasher.finish()
}
