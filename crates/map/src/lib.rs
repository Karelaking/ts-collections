//! Modular NAPI-RS map addon exporting `NativeHashMap` and `NativeTreeMap`.

pub mod hash_map;
pub mod tree_map;

pub use hash_map::NativeHashMap;
pub use tree_map::NativeTreeMap;
