//! Modular NAPI-RS queue addon exporting `NativeLinkedQueue`,
//! `NativeLinkedDeque`, and `NativePriorityQueue`.

pub mod linked_deque;
pub mod linked_queue;
pub mod priority_queue;

pub use linked_deque::NativeLinkedDeque;
pub use linked_queue::NativeLinkedQueue;
pub use priority_queue::NativePriorityQueue;
