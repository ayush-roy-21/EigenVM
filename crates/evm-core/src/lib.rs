//! Minimal EVM — Core Library
//!
//! A from-scratch interpreter for raw EVM bytecode, implementing a subset of
//! real EVM opcodes with accurate gas accounting and clean error handling.
//!
//! # Architecture
//!
//! The interpreter owns all execution state through Rust's ownership system:
//! - **Stack:** 256-bit words, max depth 1024
//! - **Memory:** Byte-addressable, word-aligned expansion with gas charging
//! - **Storage:** Key → value map simulating `SLOAD`/`SSTORE`
//! - **Gas:** Per-opcode metering with clean out-of-gas halting
//!
//! # Usage
//!
//! ```
//! use evm_core::interpreter::Interpreter;
//!
//! // PUSH1 1, PUSH1 2, ADD, STOP → computes 2 + 1 = 3
//! let bytecode = vec![0x60, 0x01, 0x60, 0x02, 0x01, 0x00];
//! let mut interp = Interpreter::new(bytecode, 1_000_000);
//! let result = interp.run();
//! assert!(result.success);
//! ```

pub mod error;
pub mod gas;
pub mod interpreter;
pub mod memory;
pub mod opcode;
pub mod stack;
pub mod storage;

// Re-export primary types for ergonomic use
pub use error::EvmError;
pub use interpreter::{ExecutionResult, Interpreter, TraceStep};
pub use opcode::Opcode;
