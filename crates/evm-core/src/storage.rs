//! EVM persistent storage (simulated).
//!
//! In the real EVM, storage is a mapping of 256-bit keys to 256-bit values
//! persisted on the blockchain. Here we simulate it with an in-memory HashMap.

use ruint::aliases::U256;
use std::collections::HashMap;

/// Key-value storage simulating EVM contract storage.
///
/// Reading a non-existent key returns zero (per EVM specification).
#[derive(Debug, Clone)]
pub struct Storage {
    data: HashMap<U256, U256>,
}

impl Storage {
    /// Creates a new empty storage.
    pub fn new() -> Self {
        Self {
            data: HashMap::new(),
        }
    }

    /// Loads the value at the given key. Returns zero if the key has never been set.
    pub fn load(&self, key: &U256) -> U256 {
        self.data.get(key).copied().unwrap_or(U256::ZERO)
    }

    /// Stores a value at the given key.
    ///
    /// Returns the previous value (or zero if unset) to enable gas refund logic.
    pub fn store(&mut self, key: U256, value: U256) -> U256 {
        let previous = self.load(&key);
        if value == U256::ZERO {
            self.data.remove(&key);
        } else {
            self.data.insert(key, value);
        }
        previous
    }

    /// Returns whether this key has ever been written to in this execution.
    ///
    /// Used for simplified warm/cold gas accounting.
    pub fn contains(&self, key: &U256) -> bool {
        self.data.contains_key(key)
    }

    /// Returns a reference to the underlying data for trace inspection.
    pub fn data(&self) -> &HashMap<U256, U256> {
        &self.data
    }

    /// Returns the number of non-zero entries in storage.
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Returns true if storage has no entries.
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
}

impl Default for Storage {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_unset_key_returns_zero() {
        let storage = Storage::new();
        assert_eq!(storage.load(&U256::from(1)), U256::ZERO);
    }

    #[test]
    fn store_and_load() {
        let mut storage = Storage::new();
        storage.store(U256::from(1), U256::from(42));
        assert_eq!(storage.load(&U256::from(1)), U256::from(42));
    }

    #[test]
    fn store_returns_previous_value() {
        let mut storage = Storage::new();
        let prev = storage.store(U256::from(1), U256::from(42));
        assert_eq!(prev, U256::ZERO);
        let prev = storage.store(U256::from(1), U256::from(99));
        assert_eq!(prev, U256::from(42));
    }

    #[test]
    fn store_zero_removes_key() {
        let mut storage = Storage::new();
        storage.store(U256::from(1), U256::from(42));
        assert!(!storage.is_empty());
        storage.store(U256::from(1), U256::ZERO);
        assert!(storage.is_empty());
        assert_eq!(storage.load(&U256::from(1)), U256::ZERO);
    }

    #[test]
    fn contains_check() {
        let mut storage = Storage::new();
        assert!(!storage.contains(&U256::from(1)));
        storage.store(U256::from(1), U256::from(42));
        assert!(storage.contains(&U256::from(1)));
    }

    #[test]
    fn multiple_keys() {
        let mut storage = Storage::new();
        storage.store(U256::from(0), U256::from(10));
        storage.store(U256::from(1), U256::from(20));
        storage.store(U256::from(2), U256::from(30));
        assert_eq!(storage.len(), 3);
        assert_eq!(storage.load(&U256::from(0)), U256::from(10));
        assert_eq!(storage.load(&U256::from(1)), U256::from(20));
        assert_eq!(storage.load(&U256::from(2)), U256::from(30));
    }
}
