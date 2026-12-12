//! Vector search status. Group 4 has no embedder, so the state is always `unavailable` (group 5 replaces this).
use crate::store::Connection;
use std::collections::HashMap;

/// `unavailable` | `building` | `ready`
pub fn status(_db: &Connection) -> &'static str {
    "unavailable"
}

/// repo -> number of chunks that have a vector.
pub fn embedded(_db: &Connection) -> HashMap<String, i64> {
    HashMap::new()
}
