//! EVM bytecode interpreter — the fetch-decode-execute engine.
//!
//! This is the core of the Minimal EVM. It takes raw bytecode and a gas limit,
//! pre-validates `JUMPDEST` positions, then runs the execution loop until
//! `STOP`, `RETURN`, `REVERT`, or an error halts execution.

use std::collections::HashSet;

use ruint::aliases::U256;
use serde::Serialize;

use crate::error::{EvmError, Result};
use crate::gas::{self, GasTracker};
use crate::memory::Memory;
use crate::opcode::Opcode;
use crate::stack::Stack;
use crate::storage::Storage;

/// A single step in the execution trace.
#[derive(Debug, Clone, Serialize)]
pub struct TraceStep {
    /// Program counter at the start of this step.
    pub pc: usize,
    /// The opcode executed.
    pub opcode: String,
    /// Gas remaining *before* this opcode executes.
    pub gas_remaining: u64,
    /// Stack snapshot (top-first) after the opcode executes.
    pub stack: Vec<String>,
    /// Memory size in bytes after this step.
    pub memory_size: usize,
}

/// The result of a completed EVM execution.
#[derive(Debug, Clone, Serialize)]
pub struct ExecutionResult {
    /// Whether execution completed successfully (STOP or RETURN).
    pub success: bool,
    /// Total gas consumed.
    pub gas_used: u64,
    /// Gas remaining after execution.
    pub gas_remaining: u64,
    /// Output data (from RETURN/REVERT), hex-encoded.
    pub output: String,
    /// The execution trace (one entry per executed opcode).
    pub trace: Vec<TraceStep>,
    /// Final storage state.
    pub storage: Vec<(String, String)>,
    /// Error message, if execution failed.
    pub error: Option<String>,
}

/// The main EVM interpreter.
///
/// Owns all execution state: bytecode, program counter, stack, memory,
/// storage, and gas tracker. Ownership prevents aliasing bugs at compile time.
pub struct Interpreter {
    /// Raw bytecode to execute.
    bytecode: Vec<u8>,
    /// Program counter (byte offset into bytecode).
    pc: usize,
    /// The 256-bit word stack.
    stack: Stack,
    /// Byte-addressable, expandable memory.
    memory: Memory,
    /// Persistent key-value storage.
    storage: Storage,
    /// Gas consumption tracker.
    gas: GasTracker,
    /// Set of valid JUMPDEST positions (pre-scanned).
    valid_jumpdests: HashSet<usize>,
    /// Execution trace buffer.
    trace: Vec<TraceStep>,
    /// Whether tracing is enabled.
    tracing_enabled: bool,
}

impl Interpreter {
    /// Creates a new interpreter for the given bytecode and gas limit.
    ///
    /// Pre-scans the bytecode to identify all valid `JUMPDEST` positions,
    /// properly skipping over PUSH immediate data bytes.
    pub fn new(bytecode: Vec<u8>, gas_limit: u64) -> Self {
        let valid_jumpdests = Self::scan_jumpdests(&bytecode);
        Self {
            bytecode,
            pc: 0,
            stack: Stack::new(),
            memory: Memory::new(),
            storage: Storage::new(),
            gas: GasTracker::new(gas_limit),
            valid_jumpdests,
            trace: Vec::new(),
            tracing_enabled: true,
        }
    }

    /// Enables or disables execution tracing.
    pub fn set_tracing(&mut self, enabled: bool) {
        self.tracing_enabled = enabled;
    }

    /// Pre-scans bytecode to find all valid JUMPDEST positions.
    ///
    /// A byte at position `i` is a valid JUMPDEST only if:
    /// 1. `bytecode[i] == 0x5b` (JUMPDEST opcode)
    /// 2. It is not part of a PUSH immediate data sequence
    fn scan_jumpdests(bytecode: &[u8]) -> HashSet<usize> {
        let mut jumpdests = HashSet::new();
        let mut i = 0;
        while i < bytecode.len() {
            let byte = bytecode[i];
            if byte == 0x5b {
                jumpdests.insert(i);
            }
            // Skip PUSH immediate bytes
            if (0x60..=0x7f).contains(&byte) {
                let push_size = (byte - 0x60 + 1) as usize;
                i += push_size; // skip the immediate data
            }
            i += 1;
        }
        jumpdests
    }

    /// Runs the bytecode to completion.
    ///
    /// Returns an `ExecutionResult` with trace, gas accounting, and output.
    /// Never panics — all errors are captured in the result.
    pub fn run(&mut self) -> ExecutionResult {
        let mut output = Vec::new();
        let mut success = true;
        let mut error_msg: Option<String> = None;

        loop {
            // Check if PC is past the end — implicit STOP
            if self.pc >= self.bytecode.len() {
                break;
            }

            // Fetch the opcode byte
            let byte = self.bytecode[self.pc];
            let step_pc = self.pc;
            let gas_before = self.gas.remaining();

            // Decode
            let opcode = match Opcode::from_byte(byte) {
                Ok(op) => op,
                Err(e) => {
                    success = false;
                    error_msg = Some(e.to_string());
                    break;
                }
            };

            // Consume base gas
            let base_cost = gas::base_gas_cost(&opcode);
            if let Err(e) = self.gas.consume(base_cost) {
                success = false;
                error_msg = Some(e.to_string());
                break;
            }

            // Execute
            let exec_result = self.execute_opcode(&opcode);

            // Record trace step
            if self.tracing_enabled {
                let stack_snap: Vec<String> = self
                    .stack
                    .snapshot_top_first()
                    .iter()
                    .map(|v| format!("0x{:x}", v))
                    .collect();

                self.trace.push(TraceStep {
                    pc: step_pc,
                    opcode: opcode.name().to_string(),
                    gas_remaining: gas_before,
                    stack: stack_snap,
                    memory_size: self.memory.size(),
                });
            }

            match exec_result {
                Ok(InstructionResult::Continue) => {
                    // Advance PC past the opcode + any immediate data
                    self.pc += 1 + opcode.push_size();
                }
                Ok(InstructionResult::Jump(dest)) => {
                    self.pc = dest;
                }
                Ok(InstructionResult::Stop) => {
                    break;
                }
                Ok(InstructionResult::Return(data)) => {
                    output = data;
                    break;
                }
                Ok(InstructionResult::Revert(data)) => {
                    output = data;
                    success = false;
                    error_msg = Some("execution reverted (Revert)".to_string());
                    break;
                }
                Err(e) => {
                    success = false;
                    error_msg = Some(e.to_string());
                    break;
                }
            }
        }

        // Build storage snapshot
        let storage_snapshot: Vec<(String, String)> = self
            .storage
            .data()
            .iter()
            .map(|(k, v)| (format!("0x{:x}", k), format!("0x{:x}", v)))
            .collect();

        ExecutionResult {
            success,
            gas_used: self.gas.used(),
            gas_remaining: self.gas.remaining(),
            output: if output.is_empty() {
                String::new()
            } else {
                format!("0x{}", hex_encode(&output))
            },
            trace: self.trace.clone(),
            storage: storage_snapshot,
            error: error_msg,
        }
    }

    /// Executes a single decoded opcode, modifying interpreter state.
    ///
    /// Returns an `InstructionResult` indicating how to advance the PC.
    fn execute_opcode(&mut self, opcode: &Opcode) -> Result<InstructionResult> {
        match opcode {
            // ── Stop ────────────────────────────────────────────────────
            Opcode::Stop => Ok(InstructionResult::Stop),

            // ── Arithmetic ──────────────────────────────────────────────
            Opcode::Add => {
                let a = self.stack.pop()?;
                let b = self.stack.pop()?;
                self.stack.push(a.wrapping_add(b))?;
                Ok(InstructionResult::Continue)
            }
            Opcode::Mul => {
                let a = self.stack.pop()?;
                let b = self.stack.pop()?;
                self.stack.push(a.wrapping_mul(b))?;
                Ok(InstructionResult::Continue)
            }
            Opcode::Sub => {
                let a = self.stack.pop()?;
                let b = self.stack.pop()?;
                self.stack.push(a.wrapping_sub(b))?;
                Ok(InstructionResult::Continue)
            }
            Opcode::Div => {
                let a = self.stack.pop()?;
                let b = self.stack.pop()?;
                // EVM: division by zero returns 0
                let result = if b == U256::ZERO {
                    U256::ZERO
                } else {
                    a / b
                };
                self.stack.push(result)?;
                Ok(InstructionResult::Continue)
            }
            Opcode::Mod => {
                let a = self.stack.pop()?;
                let b = self.stack.pop()?;
                // EVM: modulo by zero returns 0
                let result = if b == U256::ZERO {
                    U256::ZERO
                } else {
                    a % b
                };
                self.stack.push(result)?;
                Ok(InstructionResult::Continue)
            }

            // ── Comparison ──────────────────────────────────────────────
            Opcode::Lt => {
                let a = self.stack.pop()?;
                let b = self.stack.pop()?;
                self.stack.push(if a < b { U256::from(1) } else { U256::ZERO })?;
                Ok(InstructionResult::Continue)
            }
            Opcode::Gt => {
                let a = self.stack.pop()?;
                let b = self.stack.pop()?;
                self.stack.push(if a > b { U256::from(1) } else { U256::ZERO })?;
                Ok(InstructionResult::Continue)
            }
            Opcode::Eq => {
                let a = self.stack.pop()?;
                let b = self.stack.pop()?;
                self.stack.push(if a == b { U256::from(1) } else { U256::ZERO })?;
                Ok(InstructionResult::Continue)
            }
            Opcode::IsZero => {
                let a = self.stack.pop()?;
                self.stack.push(if a == U256::ZERO { U256::from(1) } else { U256::ZERO })?;
                Ok(InstructionResult::Continue)
            }

            // ── Bitwise ─────────────────────────────────────────────────
            Opcode::And => {
                let a = self.stack.pop()?;
                let b = self.stack.pop()?;
                self.stack.push(a & b)?;
                Ok(InstructionResult::Continue)
            }
            Opcode::Or => {
                let a = self.stack.pop()?;
                let b = self.stack.pop()?;
                self.stack.push(a | b)?;
                Ok(InstructionResult::Continue)
            }
            Opcode::Xor => {
                let a = self.stack.pop()?;
                let b = self.stack.pop()?;
                self.stack.push(a ^ b)?;
                Ok(InstructionResult::Continue)
            }
            Opcode::Not => {
                let a = self.stack.pop()?;
                self.stack.push(!a)?;
                Ok(InstructionResult::Continue)
            }

            // ── Stack operations ────────────────────────────────────────
            Opcode::Pop => {
                self.stack.pop()?;
                Ok(InstructionResult::Continue)
            }

            Opcode::Push(n) => {
                let n = *n as usize;
                // Read n bytes from bytecode starting after the opcode
                let start = self.pc + 1;
                let end = start + n;

                // Zero-pad if bytecode is too short (per EVM spec)
                let mut bytes = [0u8; 32];
                let available = self.bytecode.len().saturating_sub(start);
                let copy_len = n.min(available);
                if copy_len > 0 {
                    // Place the bytes right-aligned in the 32-byte buffer (big-endian)
                    bytes[32 - n..32 - n + copy_len]
                        .copy_from_slice(&self.bytecode[start..start + copy_len]);
                }
                let _ = end; // suppress unused warning
                let value = U256::from_be_bytes(bytes);
                self.stack.push(value)?;
                Ok(InstructionResult::Continue)
            }

            Opcode::Dup(n) => {
                self.stack.dup(*n as usize)?;
                Ok(InstructionResult::Continue)
            }

            Opcode::Swap(n) => {
                self.stack.swap(*n as usize)?;
                Ok(InstructionResult::Continue)
            }

            // ── Memory operations ───────────────────────────────────────
            Opcode::MLoad => {
                let offset = self.stack.pop()?;
                let offset = u256_to_usize(offset)?;
                // Charge memory expansion gas
                let expansion = self.memory.expansion_cost(offset, 32)?;
                self.gas.consume(expansion)?;
                let value = self.memory.load(offset);
                self.stack.push(value)?;
                Ok(InstructionResult::Continue)
            }
            Opcode::MStore => {
                let offset = self.stack.pop()?;
                let value = self.stack.pop()?;
                let offset = u256_to_usize(offset)?;
                // Charge memory expansion gas
                let expansion = self.memory.expansion_cost(offset, 32)?;
                self.gas.consume(expansion)?;
                self.memory.store(offset, value);
                Ok(InstructionResult::Continue)
            }
            Opcode::MStore8 => {
                let offset = self.stack.pop()?;
                let value = self.stack.pop()?;
                let offset = u256_to_usize(offset)?;
                // Charge memory expansion gas
                let expansion = self.memory.expansion_cost(offset, 1)?;
                self.gas.consume(expansion)?;
                // Store the least significant byte
                let byte = value.byte(0);
                self.memory.store8(offset, byte);
                Ok(InstructionResult::Continue)
            }

            // ── Storage operations ──────────────────────────────────────
            Opcode::SLoad => {
                let key = self.stack.pop()?;
                let value = self.storage.load(&key);
                self.stack.push(value)?;
                Ok(InstructionResult::Continue)
            }
            Opcode::SStore => {
                let key = self.stack.pop()?;
                let value = self.stack.pop()?;
                // Dynamic SSTORE gas cost
                let current = self.storage.load(&key);
                let dynamic_cost = gas::sstore_dynamic_cost(&current, &value);
                self.gas.consume(dynamic_cost)?;
                self.storage.store(key, value);
                Ok(InstructionResult::Continue)
            }

            // ── Control flow ────────────────────────────────────────────
            Opcode::Jump => {
                let dest = self.stack.pop()?;
                let dest = u256_to_usize(dest)?;
                if !self.valid_jumpdests.contains(&dest) {
                    return Err(EvmError::InvalidJump { destination: dest });
                }
                Ok(InstructionResult::Jump(dest))
            }
            Opcode::JumpI => {
                let dest = self.stack.pop()?;
                let condition = self.stack.pop()?;
                if condition != U256::ZERO {
                    let dest = u256_to_usize(dest)?;
                    if !self.valid_jumpdests.contains(&dest) {
                        return Err(EvmError::InvalidJump { destination: dest });
                    }
                    Ok(InstructionResult::Jump(dest))
                } else {
                    Ok(InstructionResult::Continue)
                }
            }
            Opcode::JumpDest => {
                // No-op — just a valid jump target marker
                Ok(InstructionResult::Continue)
            }

            // ── Environment info ────────────────────────────────────────
            Opcode::Pc => {
                self.stack.push(U256::from(self.pc))?;
                Ok(InstructionResult::Continue)
            }
            Opcode::MSize => {
                self.stack.push(U256::from(self.memory.size()))?;
                Ok(InstructionResult::Continue)
            }
            Opcode::Gas => {
                // Push gas remaining *after* the base cost has been deducted
                self.stack.push(U256::from(self.gas.remaining()))?;
                Ok(InstructionResult::Continue)
            }

            // ── Return / Revert ─────────────────────────────────────────
            Opcode::Return => {
                let offset = self.stack.pop()?;
                let size = self.stack.pop()?;
                let offset = u256_to_usize(offset)?;
                let size = u256_to_usize(size)?;
                // Charge memory expansion
                if size > 0 {
                    let expansion = self.memory.expansion_cost(offset, size)?;
                    self.gas.consume(expansion)?;
                }
                let data = self.memory.load_range(offset, size);
                Ok(InstructionResult::Return(data))
            }
            Opcode::Revert => {
                let offset = self.stack.pop()?;
                let size = self.stack.pop()?;
                let offset = u256_to_usize(offset)?;
                let size = u256_to_usize(size)?;
                // Charge memory expansion
                if size > 0 {
                    let expansion = self.memory.expansion_cost(offset, size)?;
                    self.gas.consume(expansion)?;
                }
                let data = self.memory.load_range(offset, size);
                Ok(InstructionResult::Revert(data))
            }
        }
    }
}

/// Internal result of executing a single opcode.
enum InstructionResult {
    /// Continue to next opcode (PC += 1 + push_size).
    Continue,
    /// Set PC to the given destination (JUMP/JUMPI).
    Jump(usize),
    /// Halt execution successfully (STOP).
    Stop,
    /// Halt and return output data (RETURN).
    Return(Vec<u8>),
    /// Halt and revert with output data (REVERT).
    Revert(Vec<u8>),
}

/// Safely converts a U256 to usize. Returns `InvalidMemoryAccess` if it overflows.
fn u256_to_usize(value: U256) -> Result<usize> {
    if value > U256::from(usize::MAX) {
        return Err(EvmError::InvalidMemoryAccess);
    }
    Ok(value.to::<u64>() as usize)
}

/// Hex-encode a byte slice without the "0x" prefix.
fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper: run bytecode with a generous gas limit and return the result.
    fn run(bytecode: &[u8]) -> ExecutionResult {
        let mut interp = Interpreter::new(bytecode.to_vec(), 1_000_000);
        interp.run()
    }

    // ── Arithmetic tests ────────────────────────────────────────────────

    #[test]
    fn test_add() {
        // PUSH1 3, PUSH1 5, ADD, STOP
        let result = run(&[0x60, 0x03, 0x60, 0x05, 0x01, 0x00]);
        assert!(result.success);
        // 5 + 3 = 8
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x8"]);
    }

    #[test]
    fn test_mul() {
        // PUSH1 7, PUSH1 6, MUL, STOP
        let result = run(&[0x60, 0x07, 0x60, 0x06, 0x02, 0x00]);
        assert!(result.success);
        // 6 * 7 = 42
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x2a"]);
    }

    #[test]
    fn test_sub() {
        // PUSH1 3, PUSH1 10, SUB, STOP  → 10 - 3 = 7
        let result = run(&[0x60, 0x03, 0x60, 0x0a, 0x03, 0x00]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x7"]);
    }

    #[test]
    fn test_div() {
        // PUSH1 3, PUSH1 15, DIV, STOP → 15 / 3 = 5
        let result = run(&[0x60, 0x03, 0x60, 0x0f, 0x04, 0x00]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x5"]);
    }

    #[test]
    fn test_div_by_zero() {
        // PUSH1 0, PUSH1 10, DIV → 10 / 0 = 0 (EVM spec)
        let result = run(&[0x60, 0x00, 0x60, 0x0a, 0x04, 0x00]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x0"]);
    }

    #[test]
    fn test_mod() {
        // PUSH1 3, PUSH1 10, MOD → 10 % 3 = 1
        let result = run(&[0x60, 0x03, 0x60, 0x0a, 0x06, 0x00]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x1"]);
    }

    // ── Comparison tests ────────────────────────────────────────────────

    #[test]
    fn test_lt_true() {
        // PUSH1 10, PUSH1 5, LT → 5 < 10 = 1
        let result = run(&[0x60, 0x0a, 0x60, 0x05, 0x10, 0x00]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x1"]);
    }

    #[test]
    fn test_lt_false() {
        // PUSH1 5, PUSH1 10, LT → 10 < 5 = 0
        let result = run(&[0x60, 0x05, 0x60, 0x0a, 0x10, 0x00]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x0"]);
    }

    #[test]
    fn test_gt_true() {
        // PUSH1 5, PUSH1 10, GT → 10 > 5 = 1
        let result = run(&[0x60, 0x05, 0x60, 0x0a, 0x11, 0x00]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x1"]);
    }

    #[test]
    fn test_eq_true() {
        // PUSH1 42, PUSH1 42, EQ → 1
        let result = run(&[0x60, 0x2a, 0x60, 0x2a, 0x14, 0x00]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x1"]);
    }

    #[test]
    fn test_iszero() {
        // PUSH1 0, ISZERO → 1
        let result = run(&[0x60, 0x00, 0x15, 0x00]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x1"]);

        // PUSH1 1, ISZERO → 0
        let result = run(&[0x60, 0x01, 0x15, 0x00]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x0"]);
    }

    // ── Bitwise tests ───────────────────────────────────────────────────

    #[test]
    fn test_and() {
        // PUSH1 0x0F, PUSH1 0xFF, AND → 0x0F
        let result = run(&[0x60, 0x0f, 0x60, 0xff, 0x16, 0x00]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0xf"]);
    }

    #[test]
    fn test_or() {
        // PUSH1 0x0F, PUSH1 0xF0, OR → 0xFF
        let result = run(&[0x60, 0x0f, 0x60, 0xf0, 0x17, 0x00]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0xff"]);
    }

    #[test]
    fn test_xor() {
        // PUSH1 0xFF, PUSH1 0xFF, XOR → 0x00
        let result = run(&[0x60, 0xff, 0x60, 0xff, 0x18, 0x00]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x0"]);
    }

    #[test]
    fn test_not() {
        // PUSH1 0, NOT → all 1s (U256::MAX)
        let result = run(&[0x60, 0x00, 0x19, 0x00]);
        assert!(result.success);
        let max_u256 = "0xffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff";
        assert_eq!(result.trace.last().unwrap().stack, vec![max_u256]);
    }

    // ── Stack manipulation tests ────────────────────────────────────────

    #[test]
    fn test_pop() {
        // PUSH1 1, PUSH1 2, POP → stack = [1]
        let result = run(&[0x60, 0x01, 0x60, 0x02, 0x50, 0x00]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x1"]);
    }

    #[test]
    fn test_dup1() {
        // PUSH1 42, DUP1 → stack = [42, 42]
        let result = run(&[0x60, 0x2a, 0x80, 0x00]);
        assert!(result.success);
        assert_eq!(
            result.trace.last().unwrap().stack,
            vec!["0x2a", "0x2a"]
        );
    }

    #[test]
    fn test_dup2() {
        // PUSH1 10, PUSH1 20, DUP2 → stack = [10, 20, 10] (top first)
        let result = run(&[0x60, 0x0a, 0x60, 0x14, 0x81, 0x00]);
        assert!(result.success);
        assert_eq!(
            result.trace.last().unwrap().stack,
            vec!["0xa", "0x14", "0xa"]
        );
    }

    #[test]
    fn test_swap1() {
        // PUSH1 10, PUSH1 20, SWAP1 → stack = [10, 20] (top first: 10, 20)
        let result = run(&[0x60, 0x0a, 0x60, 0x14, 0x90, 0x00]);
        assert!(result.success);
        assert_eq!(
            result.trace.last().unwrap().stack,
            vec!["0xa", "0x14"]
        );
    }

    #[test]
    fn test_push2() {
        // PUSH2 0x01FF → 511
        let result = run(&[0x61, 0x01, 0xff, 0x00]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x1ff"]);
    }

    #[test]
    fn test_push32() {
        // PUSH32 with 32 bytes
        let mut bytecode = vec![0x7f]; // PUSH32 opcode
        for i in 0..32u8 {
            bytecode.push(i);
        }
        bytecode.push(0x00); // STOP
        let result = run(&bytecode);
        assert!(result.success);
    }

    // ── Memory tests ────────────────────────────────────────────────────

    #[test]
    fn test_mstore_mload() {
        // PUSH1 42, PUSH1 0, MSTORE → store 42 at offset 0
        // PUSH1 0, MLOAD → load from offset 0 → 42
        let result = run(&[
            0x60, 0x2a, // PUSH1 42
            0x60, 0x00, // PUSH1 0
            0x52, // MSTORE
            0x60, 0x00, // PUSH1 0
            0x51, // MLOAD
            0x00, // STOP
        ]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x2a"]);
    }

    #[test]
    fn test_mstore8() {
        // PUSH1 0xFF, PUSH1 0, MSTORE8 → store 0xFF at byte 0
        // PUSH1 0, MLOAD → loads 32 bytes from offset 0
        let result = run(&[
            0x60, 0xff, // PUSH1 0xFF
            0x60, 0x00, // PUSH1 0
            0x53, // MSTORE8
            0x60, 0x00, // PUSH1 0
            0x51, // MLOAD
            0x00, // STOP
        ]);
        assert!(result.success);
        // 0xFF at byte 0, rest zeros → big-endian U256
        let expected = "0xff00000000000000000000000000000000000000000000000000000000000000";
        assert_eq!(result.trace.last().unwrap().stack, vec![expected]);
    }

    #[test]
    fn test_msize() {
        // MSIZE → 0 (no memory allocated yet)
        let result = run(&[0x59, 0x00]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x0"]);

        // PUSH1 1, PUSH1 0, MSTORE, MSIZE → 32
        let result = run(&[
            0x60, 0x01, 0x60, 0x00, 0x52, // MSTORE
            0x59, // MSIZE
            0x00, // STOP
        ]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x20"]);
    }

    // ── Storage tests ───────────────────────────────────────────────────

    #[test]
    fn test_sstore_sload() {
        // PUSH1 42, PUSH1 0, SSTORE → store 42 at key 0
        // PUSH1 0, SLOAD → load key 0 → 42
        let result = run(&[
            0x60, 0x2a, // PUSH1 42
            0x60, 0x00, // PUSH1 0
            0x55, // SSTORE
            0x60, 0x00, // PUSH1 0
            0x54, // SLOAD
            0x00, // STOP
        ]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x2a"]);
    }

    #[test]
    fn test_sload_unset() {
        // PUSH1 99, SLOAD → load unset key → 0
        let result = run(&[0x60, 0x63, 0x54, 0x00]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x0"]);
    }

    // ── Control flow tests ──────────────────────────────────────────────

    #[test]
    fn test_jump() {
        // PUSH1 4, JUMP, <invalid>, JUMPDEST, STOP
        // PC:  0     2     3        4         5
        let result = run(&[
            0x60, 0x04, // PUSH1 4
            0x56, // JUMP
            0xfe, // INVALID (should be skipped)
            0x5b, // JUMPDEST
            0x00, // STOP
        ]);
        assert!(result.success);
    }

    #[test]
    fn test_jumpi_taken() {
        // PUSH1 1 (condition true), PUSH1 5, JUMPI, <skip>, JUMPDEST, PUSH1 42, STOP
        let result = run(&[
            0x60, 0x01, // PUSH1 1 (true)
            0x60, 0x06, // PUSH1 6 (dest)
            0x57, // JUMPI
            0xfe, // INVALID (skipped)
            0x5b, // JUMPDEST at 6
            0x60, 0x2a, // PUSH1 42
            0x00, // STOP
        ]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x2a"]);
    }

    #[test]
    fn test_jumpi_not_taken() {
        // PUSH1 0 (condition false), PUSH1 6, JUMPI, PUSH1 99, STOP
        let result = run(&[
            0x60, 0x00, // PUSH1 0 (false)
            0x60, 0x06, // PUSH1 6
            0x57, // JUMPI (not taken)
            0x60, 0x63, // PUSH1 99
            0x00, // STOP
        ]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x63"]);
    }

    #[test]
    fn test_invalid_jump() {
        // PUSH1 3, JUMP → position 3 is not a JUMPDEST
        let result = run(&[
            0x60, 0x03, // PUSH1 3
            0x56, // JUMP
            0x00, // STOP (not a JUMPDEST)
        ]);
        assert!(!result.success);
        assert!(result.error.unwrap().contains("invalid jump"));
    }

    #[test]
    fn test_pc() {
        // PC → pushes 0
        // PUSH1 1
        // PC → pushes 3
        let result = run(&[
            0x58, // PC → 0
            0x60, 0x01, // PUSH1 1
            0x58, // PC → 3
            0x00, // STOP
        ]);
        assert!(result.success);
        assert_eq!(
            result.trace.last().unwrap().stack,
            vec!["0x3", "0x1", "0x0"]
        );
    }

    #[test]
    fn test_gas() {
        // GAS → pushes remaining gas
        let result = run(&[0x5a, 0x00]);
        assert!(result.success);
        // GAS costs 2, so remaining = 1_000_000 - 2 = 999_998
        assert_eq!(
            result.trace.last().unwrap().stack,
            vec![format!("0x{:x}", 999_998u64)]
        );
    }

    // ── Return / Revert tests ───────────────────────────────────────────

    #[test]
    fn test_return() {
        // PUSH1 42, PUSH1 0, MSTORE, PUSH1 32, PUSH1 0, RETURN
        let result = run(&[
            0x60, 0x2a, // PUSH1 42
            0x60, 0x00, // PUSH1 0
            0x52, // MSTORE
            0x60, 0x20, // PUSH1 32
            0x60, 0x00, // PUSH1 0
            0xf3, // RETURN
        ]);
        assert!(result.success);
        assert!(!result.output.is_empty());
    }

    #[test]
    fn test_revert() {
        // PUSH1 0, PUSH1 0, REVERT
        let result = run(&[
            0x60, 0x00, // PUSH1 0
            0x60, 0x00, // PUSH1 0
            0xfd, // REVERT
        ]);
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("execution reverted (Revert)"));
    }

    // ── Error handling tests ────────────────────────────────────────────

    #[test]
    fn test_stack_underflow() {
        // ADD with empty stack
        let result = run(&[0x01]);
        assert!(!result.success);
        assert!(result.error.unwrap().contains("stack underflow"));
    }

    #[test]
    fn test_invalid_opcode() {
        let result = run(&[0xfe]);
        assert!(!result.success);
        assert!(result.error.unwrap().contains("invalid opcode"));
    }

    #[test]
    fn test_out_of_gas() {
        // PUSH1 1, PUSH1 1, ADD — costs 3+3+3 = 9, give it only 8
        let mut interp = Interpreter::new(vec![0x60, 0x01, 0x60, 0x01, 0x01, 0x00], 8);
        let result = interp.run();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("out of gas"));
    }

    #[test]
    fn test_empty_bytecode() {
        let result = run(&[]);
        assert!(result.success);
        assert_eq!(result.gas_used, 0);
    }

    // ── Integration tests ───────────────────────────────────────────────

    #[test]
    fn test_counter_contract() {
        // Counter: load slot 0, add 1, store back to slot 0
        // PUSH1 0, SLOAD, PUSH1 1, ADD, PUSH1 0, SSTORE, STOP
        let bytecode = vec![
            0x60, 0x00, // PUSH1 0 (key)
            0x54, // SLOAD
            0x60, 0x01, // PUSH1 1
            0x01, // ADD
            0x60, 0x00, // PUSH1 0 (key)
            0x55, // SSTORE
            0x00, // STOP
        ];
        let result = run(&bytecode);
        assert!(result.success);
        // Storage should have key 0 → value 1
        assert!(result.storage.iter().any(|(k, v)| k == "0x0" && v == "0x1"));
    }

    #[test]
    fn test_fibonacci_like() {
        // Compute: push 1, push 1, then add them → 2
        // This is a simplified fib step
        let result = run(&[
            0x60, 0x01, // PUSH1 1
            0x60, 0x01, // PUSH1 1
            0x01, // ADD → 2
            0x00, // STOP
        ]);
        assert!(result.success);
        assert_eq!(result.trace.last().unwrap().stack, vec!["0x2"]);
    }

    #[test]
    fn test_wrapping_arithmetic() {
        // SUB: 0 - 1 should wrap to U256::MAX
        let result = run(&[
            0x60, 0x01, // PUSH1 1
            0x60, 0x00, // PUSH1 0
            0x03, // SUB → 0 - 1 = U256::MAX
            0x00, // STOP
        ]);
        assert!(result.success);
        let max = "0xffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff";
        assert_eq!(result.trace.last().unwrap().stack, vec![max]);
    }
}
