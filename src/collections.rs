//! Deterministic map and set aliases for compiler state.
//!
//! `std::collections::HashMap` seeds its hasher randomly per process, so
//! iteration order changes between runs. Several compiler passes are
//! order-sensitive, and the emitted Wasm must be reproducible, so
//! compiler-internal maps use a fixed-seed hasher instead. Import these
//! aliases rather than the `std` types.

use std::hash::BuildHasherDefault;

/// The hasher used by compiler-internal maps. `DefaultHasher` is created with
/// fixed keys, unlike the randomly seeded `RandomState`.
pub type CompilerHasher = BuildHasherDefault<std::collections::hash_map::DefaultHasher>;

pub type HashMap<K, V> = std::collections::HashMap<K, V, CompilerHasher>;
pub type HashSet<T> = std::collections::HashSet<T, CompilerHasher>;
