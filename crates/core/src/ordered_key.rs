//! Comparable key wrapper enabling O(log n) `BTreeMap` / `BTreeSet` fast paths
//! for homogeneous comparable JS values (`null`, `undefined`, non-NaN `number`,
//! UTF-16 `string`, `bigint`, `boolean`, and non-NaN `Date`).

use std::cmp::Ordering;
use std::rc::Rc;

use napi::{sys, Result};

use crate::value::{BigIntValue, StoredValue};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NonNullishKind {
    Number,
    String,
    BigInt,
    Boolean,
    Date,
}

/// Ordered key for a single active `NonNullishKind` plus optional `null`/`undefined`.
#[derive(Clone, Debug)]
pub enum DefaultOrdKey {
    Null,
    Undefined,
    Number(f64),
    String(Rc<[u16]>),
    BigInt(Rc<BigIntValue>),
    Boolean(bool),
    Date(f64),
}

impl DefaultOrdKey {
    pub fn try_from_stored(env: sys::napi_env, value: &StoredValue) -> Result<Option<Self>> {
        match value {
            StoredValue::Null => Ok(Some(Self::Null)),
            StoredValue::Undefined => Ok(Some(Self::Undefined)),
            StoredValue::Number(n) if !n.is_nan() => {
                let normalized = if *n == 0.0 { 0.0 } else { *n };
                Ok(Some(Self::Number(normalized)))
            }
            StoredValue::String(s) => Ok(Some(Self::String(Rc::clone(s)))),
            StoredValue::BigInt(bi) => Ok(Some(Self::BigInt(Rc::clone(bi)))),
            StoredValue::Boolean(b) => Ok(Some(Self::Boolean(*b))),
            StoredValue::Ref(_) => {
                if let Some(t) = value.as_date_time(env)? {
                    if !t.is_nan() {
                        let normalized = if t == 0.0 { 0.0 } else { t };
                        return Ok(Some(Self::Date(normalized)));
                    }
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    pub fn non_nullish_kind(&self) -> Option<NonNullishKind> {
        match self {
            Self::Null | Self::Undefined => None,
            Self::Number(_) => Some(NonNullishKind::Number),
            Self::String(_) => Some(NonNullishKind::String),
            Self::BigInt(_) => Some(NonNullishKind::BigInt),
            Self::Boolean(_) => Some(NonNullishKind::Boolean),
            Self::Date(_) => Some(NonNullishKind::Date),
        }
    }

    fn rank(&self) -> u8 {
        match self {
            Self::Null => 0,
            Self::Undefined => 1,
            _ => 2,
        }
    }
}

impl PartialEq for DefaultOrdKey {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for DefaultOrdKey {}

impl Ord for DefaultOrdKey {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Null, Self::Null) | (Self::Undefined, Self::Undefined) => Ordering::Equal,
            (Self::Number(a), Self::Number(b)) => a.total_cmp(b),
            (Self::String(a), Self::String(b)) => a.cmp(b),
            (Self::BigInt(a), Self::BigInt(b)) => a.cmp(b),
            (Self::Boolean(a), Self::Boolean(b)) => a.cmp(b),
            (Self::Date(a), Self::Date(b)) => a.total_cmp(b),
            _ => self.rank().cmp(&other.rank()),
        }
    }
}

impl PartialOrd for DefaultOrdKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
