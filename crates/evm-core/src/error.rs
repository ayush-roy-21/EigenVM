//! Typed error handling for the Minimal EVM interpreter.
//!
//! Every failure mode is represented as a variant of [`EvmError`], ensuring
//! the interpreter never panics on malformed input. All public APIs return
//! `Result<T, EvmError>` instead of using unwrap/expect.

use std::fmt;

/// The central error type for all EVM execution failures.
///
/// Each variant captures enough context for meaningful diagnostics without
/// exposing internal implementation details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvmError {
    /// Attempted to push onto a full stack (depth = 1024).
    StackOverflow,

    /// Attempted to pop or peek beyond available stack items.
    StackUnderflow {
        /// Number of items the operation needed.
        needed: usize,
        /// Number of items actually on the stack.
        had: usize,
    },

    /// Jump target is not a valid `JUMPDEST` position.
    InvalidJump {
        /// The byte offset that was targeted.
        destination: usize,
    },

    /// Encountered an unrecognized opcode byte.
    InvalidOpcode {
        /// The raw byte value.
        opcode: u8,
    },

    /// Execution ran out of gas.
    OutOfGas {
        /// Gas units the operation required.
        needed: u64,
        /// Gas units that were available.
        remaining: u64,
    },

    /// A memory offset or size overflowed `usize`.
    InvalidMemoryAccess,

    /// Program counter advanced past the end of bytecode.
    PcOutOfBounds,

    /// Attempted a state-modifying operation in a static context.
    /// Reserved for future `STATICCALL` support.
    WriteProtection,
}

impl fmt::Display for EvmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StackOverflow => write!(f, "stack overflow: maximum depth 1024 exceeded"),
            Self::StackUnderflow { needed, had } => {
                write!(f, "stack underflow: needed {needed} items, had {had}")
            }
            Self::InvalidJump { destination } => {
                write!(f, "invalid jump destination: 0x{destination:04x}")
            }
            Self::InvalidOpcode { opcode } => {
                write!(f, "invalid opcode: 0x{opcode:02x}")
            }
            Self::OutOfGas { needed, remaining } => {
                write!(f, "out of gas: needed {needed}, remaining {remaining}")
            }
            Self::InvalidMemoryAccess => write!(f, "invalid memory access: offset overflow"),
            Self::PcOutOfBounds => write!(f, "program counter out of bounds"),
            Self::WriteProtection => write!(f, "write protection violation"),
        }
    }
}

impl std::error::Error for EvmError {}

/// Convenience type alias used throughout the crate.
pub type Result<T> = std::result::Result<T, EvmError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_display_messages() {
        assert_eq!(
            EvmError::StackOverflow.to_string(),
            "stack overflow: maximum depth 1024 exceeded"
        );
        assert_eq!(
            EvmError::StackUnderflow { needed: 2, had: 1 }.to_string(),
            "stack underflow: needed 2 items, had 1"
        );
        assert_eq!(
            EvmError::InvalidJump { destination: 0xff }.to_string(),
            "invalid jump destination: 0x00ff"
        );
        assert_eq!(
            EvmError::InvalidOpcode { opcode: 0xfe }.to_string(),
            "invalid opcode: 0xfe"
        );
        assert_eq!(
            EvmError::OutOfGas {
                needed: 100,
                remaining: 50
            }
            .to_string(),
            "out of gas: needed 100, remaining 50"
        );
    }

    #[test]
    fn error_is_eq() {
        assert_eq!(EvmError::StackOverflow, EvmError::StackOverflow);
        assert_ne!(
            EvmError::StackUnderflow { needed: 1, had: 0 },
            EvmError::StackUnderflow { needed: 2, had: 0 }
        );
    }
}
