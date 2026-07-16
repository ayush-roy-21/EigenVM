//! EVM stack implementation.
//!
//! The EVM stack holds 256-bit words with a maximum depth of 1024.
//! All overflow/underflow conditions return typed errors instead of panicking.

use crate::error::{EvmError, Result};
use ruint::aliases::U256;

/// Maximum stack depth per the Ethereum specification.
const MAX_STACK_DEPTH: usize = 1024;

/// A 256-bit word stack with bounded depth.
///
/// The stack grows upward: index 0 is the bottom, `len() - 1` is the top.
/// All operations return `Result` to handle overflow/underflow gracefully.
#[derive(Debug, Clone)]
pub struct Stack {
    data: Vec<U256>,
}

impl Stack {
    /// Creates a new empty stack.
    pub fn new() -> Self {
        Self {
            data: Vec::with_capacity(64), // Pre-allocate for typical usage
        }
    }

    /// Pushes a value onto the top of the stack.
    ///
    /// Returns `EvmError::StackOverflow` if the stack already contains 1024 items.
    pub fn push(&mut self, value: U256) -> Result<()> {
        if self.data.len() >= MAX_STACK_DEPTH {
            return Err(EvmError::StackOverflow);
        }
        self.data.push(value);
        Ok(())
    }

    /// Pops and returns the top value from the stack.
    ///
    /// Returns `EvmError::StackUnderflow` if the stack is empty.
    pub fn pop(&mut self) -> Result<U256> {
        self.data.pop().ok_or(EvmError::StackUnderflow {
            needed: 1,
            had: 0,
        })
    }

    /// Returns a reference to the item at `depth` from the top (0 = top).
    ///
    /// Returns `EvmError::StackUnderflow` if depth >= stack length.
    pub fn peek(&self, depth: usize) -> Result<&U256> {
        if depth >= self.data.len() {
            return Err(EvmError::StackUnderflow {
                needed: depth + 1,
                had: self.data.len(),
            });
        }
        Ok(&self.data[self.data.len() - 1 - depth])
    }

    /// Swaps the top item with the item at `depth` positions below it.
    ///
    /// `depth` is 1-indexed: `swap(1)` swaps the top two items (SWAP1).
    /// Returns `EvmError::StackUnderflow` if the stack doesn't have enough items.
    pub fn swap(&mut self, depth: usize) -> Result<()> {
        let len = self.data.len();
        if depth >= len {
            return Err(EvmError::StackUnderflow {
                needed: depth + 1,
                had: len,
            });
        }
        let top = len - 1;
        let target = len - 1 - depth;
        self.data.swap(top, target);
        Ok(())
    }

    /// Duplicates the item at `depth` from the top and pushes the copy.
    ///
    /// `depth` is 1-indexed: `dup(1)` duplicates the top item (DUP1).
    /// Returns `EvmError::StackOverflow` if stack is full, or
    /// `EvmError::StackUnderflow` if depth exceeds stack size.
    pub fn dup(&mut self, depth: usize) -> Result<()> {
        if self.data.len() >= MAX_STACK_DEPTH {
            return Err(EvmError::StackOverflow);
        }
        let idx = depth - 1; // DUP1 means peek(0), DUP2 means peek(1), etc.
        let value = *self.peek(idx)?;
        self.data.push(value);
        Ok(())
    }

    /// Returns the current number of items on the stack.
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Returns true if the stack is empty.
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns a slice of the stack data for trace inspection.
    ///
    /// Index 0 is the bottom, last element is the top.
    pub fn data(&self) -> &[U256] {
        &self.data
    }

    /// Returns a snapshot of the stack as a Vec, ordered top to bottom.
    ///
    /// Used for trace output where top-first ordering is conventional.
    pub fn snapshot_top_first(&self) -> Vec<U256> {
        self.data.iter().rev().copied().collect()
    }
}

impl Default for Stack {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_and_pop() {
        let mut stack = Stack::new();
        stack.push(U256::from(42)).unwrap();
        stack.push(U256::from(99)).unwrap();
        assert_eq!(stack.pop().unwrap(), U256::from(99));
        assert_eq!(stack.pop().unwrap(), U256::from(42));
    }

    #[test]
    fn pop_empty_returns_underflow() {
        let mut stack = Stack::new();
        assert_eq!(
            stack.pop(),
            Err(EvmError::StackUnderflow { needed: 1, had: 0 })
        );
    }

    #[test]
    fn push_overflow() {
        let mut stack = Stack::new();
        for i in 0..1024 {
            stack.push(U256::from(i)).unwrap();
        }
        assert_eq!(stack.push(U256::from(1025)), Err(EvmError::StackOverflow));
    }

    #[test]
    fn peek_top() {
        let mut stack = Stack::new();
        stack.push(U256::from(10)).unwrap();
        stack.push(U256::from(20)).unwrap();
        assert_eq!(*stack.peek(0).unwrap(), U256::from(20)); // top
        assert_eq!(*stack.peek(1).unwrap(), U256::from(10)); // below top
    }

    #[test]
    fn peek_out_of_range() {
        let mut stack = Stack::new();
        stack.push(U256::from(1)).unwrap();
        assert_eq!(
            stack.peek(1),
            Err(EvmError::StackUnderflow { needed: 2, had: 1 })
        );
    }

    #[test]
    fn swap_top_two() {
        let mut stack = Stack::new();
        stack.push(U256::from(10)).unwrap();
        stack.push(U256::from(20)).unwrap();
        stack.swap(1).unwrap(); // SWAP1: swap top with item 1 below
        assert_eq!(stack.pop().unwrap(), U256::from(10));
        assert_eq!(stack.pop().unwrap(), U256::from(20));
    }

    #[test]
    fn swap_underflow() {
        let mut stack = Stack::new();
        stack.push(U256::from(1)).unwrap();
        assert_eq!(
            stack.swap(1),
            Err(EvmError::StackUnderflow { needed: 2, had: 1 })
        );
    }

    #[test]
    fn dup_top() {
        let mut stack = Stack::new();
        stack.push(U256::from(42)).unwrap();
        stack.dup(1).unwrap(); // DUP1: duplicate top
        assert_eq!(stack.len(), 2);
        assert_eq!(stack.pop().unwrap(), U256::from(42));
        assert_eq!(stack.pop().unwrap(), U256::from(42));
    }

    #[test]
    fn dup_deep() {
        let mut stack = Stack::new();
        stack.push(U256::from(10)).unwrap();
        stack.push(U256::from(20)).unwrap();
        stack.push(U256::from(30)).unwrap();
        stack.dup(3).unwrap(); // DUP3: duplicate bottom item
        assert_eq!(stack.pop().unwrap(), U256::from(10));
    }

    #[test]
    fn snapshot_top_first() {
        let mut stack = Stack::new();
        stack.push(U256::from(1)).unwrap();
        stack.push(U256::from(2)).unwrap();
        stack.push(U256::from(3)).unwrap();
        let snap = stack.snapshot_top_first();
        assert_eq!(snap, vec![U256::from(3), U256::from(2), U256::from(1)]);
    }

    #[test]
    fn len_and_is_empty() {
        let mut stack = Stack::new();
        assert!(stack.is_empty());
        assert_eq!(stack.len(), 0);
        stack.push(U256::from(1)).unwrap();
        assert!(!stack.is_empty());
        assert_eq!(stack.len(), 1);
    }
}
