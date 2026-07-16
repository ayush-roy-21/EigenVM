//! EVM byte-addressable memory.
//!
//! Memory is a contiguous byte array that expands in 32-byte word increments.
//! Gas is charged for expansion based on the Yellow Paper formula:
//! `cost = 3 * words + words² / 512`

use ruint::aliases::U256;

/// Byte-addressable, dynamically expandable memory.
///
/// Always aligned to 32-byte word boundaries. Reads beyond the current size
/// return zero bytes; writes beyond the current size trigger expansion.
#[derive(Debug, Clone)]
pub struct Memory {
    data: Vec<u8>,
}

impl Memory {
    /// Creates a new empty memory region.
    pub fn new() -> Self {
        Self { data: Vec::new() }
    }

    /// Returns the current memory size in bytes (always a multiple of 32).
    pub fn size(&self) -> usize {
        self.data.len()
    }

    /// Returns the current memory size in 32-byte words.
    pub fn word_count(&self) -> usize {
        self.data.len() / 32
    }

    /// Ensures memory is at least `new_size` bytes, expanding with zeroes
    /// and rounding up to the next 32-byte boundary if needed.
    fn expand_to(&mut self, new_size: usize) {
        if new_size > self.data.len() {
            // Round up to next 32-byte word
            let words = new_size.div_ceil(32);
            self.data.resize(words * 32, 0);
        }
    }

    /// Loads a 32-byte (256-bit) word from the given byte offset.
    ///
    /// If the read extends beyond current memory, the memory is expanded first.
    pub fn load(&mut self, offset: usize) -> U256 {
        let end = offset + 32;
        self.expand_to(end);
        let mut bytes = [0u8; 32];
        bytes.copy_from_slice(&self.data[offset..offset + 32]);
        U256::from_be_bytes(bytes)
    }

    /// Stores a 32-byte (256-bit) word at the given byte offset (big-endian).
    ///
    /// Expands memory if the write extends beyond the current size.
    pub fn store(&mut self, offset: usize, value: U256) {
        let end = offset + 32;
        self.expand_to(end);
        let bytes = value.to_be_bytes::<32>();
        self.data[offset..offset + 32].copy_from_slice(&bytes);
    }

    /// Stores a single byte at the given offset.
    ///
    /// Expands memory if the write extends beyond the current size.
    pub fn store8(&mut self, offset: usize, value: u8) {
        self.expand_to(offset + 1);
        self.data[offset] = value;
    }

    /// Reads a region of memory as a byte slice.
    ///
    /// Expands memory if needed. Returns a `Vec<u8>` to avoid lifetime issues.
    pub fn load_range(&mut self, offset: usize, size: usize) -> Vec<u8> {
        if size == 0 {
            return Vec::new();
        }
        self.expand_to(offset + size);
        self.data[offset..offset + size].to_vec()
    }

    /// Calculates the gas cost of memory at a given word count using the
    /// Yellow Paper formula: `cost = 3 * words + words² / 512`.
    fn memory_cost_for_words(words: usize) -> u64 {
        let w = words as u64;
        3 * w + (w * w) / 512
    }

    /// Calculates the *additional* gas cost for expanding memory to accommodate
    /// an access at `[offset, offset + size)`.
    ///
    /// Returns 0 if no expansion is needed. This should be called *before*
    /// the actual memory operation so gas can be charged first.
    pub fn expansion_cost(&self, offset: usize, size: usize) -> u64 {
        if size == 0 {
            return 0;
        }
        let new_end = offset + size;
        let new_words = new_end.div_ceil(32);
        let current_words = self.word_count();
        if new_words <= current_words {
            return 0;
        }
        let new_cost = Self::memory_cost_for_words(new_words);
        let current_cost = Self::memory_cost_for_words(current_words);
        new_cost - current_cost
    }

    /// Returns a reference to the raw memory bytes for trace inspection.
    pub fn data(&self) -> &[u8] {
        &self.data
    }
}

impl Default for Memory {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_memory_is_empty() {
        let mem = Memory::new();
        assert_eq!(mem.size(), 0);
        assert_eq!(mem.word_count(), 0);
    }

    #[test]
    fn store_and_load_word() {
        let mut mem = Memory::new();
        let value = U256::from(0xDEADBEEFu64);
        mem.store(0, value);
        assert_eq!(mem.load(0), value);
        assert_eq!(mem.size(), 32);
    }

    #[test]
    fn store_expands_to_word_boundary() {
        let mut mem = Memory::new();
        mem.store(0, U256::from(1));
        assert_eq!(mem.size(), 32);

        // Storing at offset 31 needs bytes 31..63, so 2 words
        mem.store(31, U256::from(2));
        assert_eq!(mem.size(), 64);
    }

    #[test]
    fn store8_single_byte() {
        let mut mem = Memory::new();
        mem.store8(0, 0x42);
        assert_eq!(mem.data()[0], 0x42);
        // Memory expands to 32 bytes (one word)
        assert_eq!(mem.size(), 32);
    }

    #[test]
    fn load_zero_pads() {
        let mut mem = Memory::new();
        // Loading from empty memory should return 0 and expand
        let val = mem.load(0);
        assert_eq!(val, U256::ZERO);
        assert_eq!(mem.size(), 32);
    }

    #[test]
    fn expansion_cost_no_expansion() {
        let mut mem = Memory::new();
        mem.store(0, U256::from(1)); // now 1 word
        assert_eq!(mem.expansion_cost(0, 32), 0); // no expansion needed
    }

    #[test]
    fn expansion_cost_one_to_two_words() {
        let mut mem = Memory::new();
        mem.store(0, U256::from(1)); // 1 word = 32 bytes
        // cost(1 word) = 3*1 + 1/512 = 3
        // cost(2 words) = 3*2 + 4/512 = 6
        // expansion = 6 - 3 = 3
        let cost = mem.expansion_cost(32, 32);
        assert_eq!(cost, 3);
    }

    #[test]
    fn expansion_cost_empty_to_one_word() {
        let mem = Memory::new();
        // cost(0) = 0, cost(1 word) = 3
        let cost = mem.expansion_cost(0, 32);
        assert_eq!(cost, 3);
    }

    #[test]
    fn expansion_cost_zero_size() {
        let mem = Memory::new();
        assert_eq!(mem.expansion_cost(1000, 0), 0);
    }

    #[test]
    fn load_range_basic() {
        let mut mem = Memory::new();
        mem.store8(0, 0xAA);
        mem.store8(1, 0xBB);
        mem.store8(2, 0xCC);
        let data = mem.load_range(0, 3);
        assert_eq!(data, vec![0xAA, 0xBB, 0xCC]);
    }

    #[test]
    fn load_range_empty() {
        let mut mem = Memory::new();
        let data = mem.load_range(100, 0);
        assert!(data.is_empty());
        assert_eq!(mem.size(), 0); // no expansion for size=0
    }

    #[test]
    fn big_endian_encoding() {
        let mut mem = Memory::new();
        // Store 0x01 at offset 0 — should be at byte 31 (big-endian)
        mem.store(0, U256::from(1));
        assert_eq!(mem.data()[31], 1);
        assert_eq!(mem.data()[0], 0);
    }
}
