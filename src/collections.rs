//! Deterministic map and set aliases for compiler state.
//!
//! `std::collections::HashMap` seeds its hasher randomly per process, so
//! iteration order changes between runs. Several compiler passes are
//! order-sensitive, and the emitted Wasm must be reproducible, so
//! compiler-internal maps use a fixed-seed hasher instead. Import these
//! aliases rather than the `std` types.
//!
//! Iteration order is deterministic but not sorted; state whose order is
//! semantically meaningful should still use an ordered container.

use std::hash::{BuildHasherDefault, Hasher};

/// A stable FxHash-style hasher.
///
/// `std::collections::hash_map::DefaultHasher` is explicitly unspecified
/// across Rust releases, which would let a toolchain update change the
/// emitted Wasm. This hasher is fixed forever: the byte order is explicit and
/// the algorithm must not change without refreshing every golden hash.
#[derive(Default)]
pub struct CompilerHasher {
    hash: u64,
}

impl CompilerHasher {
    const MULTIPLIER: u64 = 0x51_7c_c1_b7_27_22_0a_95;

    fn add(&mut self, value: u64) {
        self.hash = (self.hash.rotate_left(5) ^ value).wrapping_mul(Self::MULTIPLIER);
    }
}

impl Hasher for CompilerHasher {
    fn write(&mut self, bytes: &[u8]) {
        // The final chunk is zero-padded, so `write([1])` and `write([1, 0])`
        // hash alike. Rust's `Hash` implementations are self-delimiting
        // (`str` appends 0xff), so this is safe for map keys.
        for chunk in bytes.chunks(8) {
            let mut word = [0u8; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.add(u64::from_le_bytes(word));
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.add(u64::from(value));
    }

    fn write_u16(&mut self, value: u16) {
        self.add(u64::from(value));
    }

    fn write_u32(&mut self, value: u32) {
        self.add(u64::from(value));
    }

    fn write_u64(&mut self, value: u64) {
        self.add(value);
    }

    fn write_u128(&mut self, value: u128) {
        self.add(value as u64);
        self.add((value >> 64) as u64);
    }

    fn write_usize(&mut self, value: usize) {
        self.add(value as u64);
    }

    fn finish(&self) -> u64 {
        self.hash
    }
}

#[allow(clippy::disallowed_types)]
pub type HashMap<K, V> = std::collections::HashMap<K, V, BuildHasherDefault<CompilerHasher>>;
#[allow(clippy::disallowed_types)]
pub type HashSet<T> = std::collections::HashSet<T, BuildHasherDefault<CompilerHasher>>;

#[cfg(test)]
mod tests {
    use super::CompilerHasher;
    use std::hash::{Hash, Hasher};

    fn hash_of(value: &impl Hash) -> u64 {
        let mut hasher = CompilerHasher::default();
        value.hash(&mut hasher);
        hasher.finish()
    }

    #[test]
    fn hash_values_are_locked() {
        // These pin the algorithm: changing the hasher changes every emitted
        // Wasm hash, so it must be a deliberate decision with a golden refresh.
        assert_eq!(
            (hash_of(&"abc"), hash_of(&42_u32), hash_of(&(1_u32, "x"))),
            (
                18192745428050698086,
                6807129317463932018,
                9035151150626500510
            )
        );
    }
}
