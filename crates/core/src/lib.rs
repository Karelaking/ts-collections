//! Shared JavaScript value representation, equality, hashing, comparison,
//! and error helpers used across all modular `ts-collections` NAPI-RS crates.

pub mod compare;
pub mod error;
pub mod object_id;
pub mod ordered_key;
pub mod value;

pub use compare::{compare_comparable_values, compare_with_optional_comparator};
pub use error::{
    collection_empty_error, comparator_required_error, index_out_of_bounds_error,
    invalid_index_range_error, no_more_elements_error,
};
pub use object_id::ObjectIdTable;
pub use ordered_key::{DefaultOrdKey, NonNullishKind};
pub use value::{create_js_tuple2, BigIntValue, PrimitiveKey, StoredValue};
