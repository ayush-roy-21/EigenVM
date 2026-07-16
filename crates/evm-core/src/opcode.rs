//! EVM opcode definitions and bytecode decoding.
//!
//! Maps every in-scope opcode to its byte value and provides decoding from
//! raw bytes. The enum is `repr(u8)` so the compiler can optimize `match`
//! dispatch into a jump table.

use crate::error::{EvmError, Result};
use std::fmt;

/// All supported EVM opcodes.
///
/// Byte values follow the Ethereum Yellow Paper / [evm.codes](https://www.evm.codes/).
/// Only the subset defined in the project scope is included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Opcode {
    // 0x00 — Stop and arithmetic
    Stop,
    Add,
    Mul,
    Sub,
    Div,
    Mod,

    // 0x10 — Comparison & bitwise logic
    Lt,
    Gt,
    Eq,
    IsZero,
    And,
    Or,
    Xor,
    Not,

    // 0x50 — Stack, memory, storage, flow
    Pop,
    MLoad,
    MStore,
    MStore8,
    SLoad,
    SStore,
    Jump,
    JumpI,
    Pc,
    MSize,
    Gas,
    JumpDest,

    // 0x60–0x7f — Push operations
    /// PUSH1 through PUSH32. The inner value is the number of bytes to push (1..=32).
    Push(u8),

    // 0x80–0x8f — Duplication operations
    /// DUP1 through DUP16. The inner value is the stack depth (1..=16).
    Dup(u8),

    // 0x90–0x9f — Exchange operations
    /// SWAP1 through SWAP16. The inner value is the swap depth (1..=16).
    Swap(u8),

    // 0xf3, 0xfd — Return / Revert
    Return,
    Revert,
}

impl Opcode {
    /// Decode a single byte into an `Opcode`.
    ///
    /// Returns `Err(EvmError::InvalidOpcode)` for unrecognized bytes.
    pub fn from_byte(byte: u8) -> Result<Self> {
        match byte {
            0x00 => Ok(Self::Stop),
            0x01 => Ok(Self::Add),
            0x02 => Ok(Self::Mul),
            0x03 => Ok(Self::Sub),
            0x04 => Ok(Self::Div),
            0x06 => Ok(Self::Mod),

            0x10 => Ok(Self::Lt),
            0x11 => Ok(Self::Gt),
            0x14 => Ok(Self::Eq),
            0x15 => Ok(Self::IsZero),
            0x16 => Ok(Self::And),
            0x17 => Ok(Self::Or),
            0x18 => Ok(Self::Xor),
            0x19 => Ok(Self::Not),

            0x50 => Ok(Self::Pop),
            0x51 => Ok(Self::MLoad),
            0x52 => Ok(Self::MStore),
            0x53 => Ok(Self::MStore8),
            0x54 => Ok(Self::SLoad),
            0x55 => Ok(Self::SStore),
            0x56 => Ok(Self::Jump),
            0x57 => Ok(Self::JumpI),
            0x58 => Ok(Self::Pc),
            0x59 => Ok(Self::MSize),
            0x5a => Ok(Self::Gas),
            0x5b => Ok(Self::JumpDest),

            0x60..=0x7f => Ok(Self::Push(byte - 0x60 + 1)),

            0x80..=0x8f => Ok(Self::Dup(byte - 0x80 + 1)),

            0x90..=0x9f => Ok(Self::Swap(byte - 0x90 + 1)),

            0xf3 => Ok(Self::Return),
            0xfd => Ok(Self::Revert),

            _ => Err(EvmError::InvalidOpcode { opcode: byte }),
        }
    }

    /// Returns the byte value of this opcode.
    pub fn to_byte(&self) -> u8 {
        match self {
            Self::Stop => 0x00,
            Self::Add => 0x01,
            Self::Mul => 0x02,
            Self::Sub => 0x03,
            Self::Div => 0x04,
            Self::Mod => 0x06,

            Self::Lt => 0x10,
            Self::Gt => 0x11,
            Self::Eq => 0x14,
            Self::IsZero => 0x15,
            Self::And => 0x16,
            Self::Or => 0x17,
            Self::Xor => 0x18,
            Self::Not => 0x19,

            Self::Pop => 0x50,
            Self::MLoad => 0x51,
            Self::MStore => 0x52,
            Self::MStore8 => 0x53,
            Self::SLoad => 0x54,
            Self::SStore => 0x55,
            Self::Jump => 0x56,
            Self::JumpI => 0x57,
            Self::Pc => 0x58,
            Self::MSize => 0x59,
            Self::Gas => 0x5a,
            Self::JumpDest => 0x5b,

            Self::Push(n) => 0x60 + n - 1,
            Self::Dup(n) => 0x80 + n - 1,
            Self::Swap(n) => 0x90 + n - 1,

            Self::Return => 0xf3,
            Self::Revert => 0xfd,
        }
    }

    /// For PUSH opcodes, returns the number of immediate bytes to read.
    /// Returns 0 for all other opcodes.
    pub fn push_size(&self) -> usize {
        match self {
            Self::Push(n) => *n as usize,
            _ => 0,
        }
    }

    /// Returns the human-readable mnemonic for this opcode.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Stop => "STOP",
            Self::Add => "ADD",
            Self::Mul => "MUL",
            Self::Sub => "SUB",
            Self::Div => "DIV",
            Self::Mod => "MOD",
            Self::Lt => "LT",
            Self::Gt => "GT",
            Self::Eq => "EQ",
            Self::IsZero => "ISZERO",
            Self::And => "AND",
            Self::Or => "OR",
            Self::Xor => "XOR",
            Self::Not => "NOT",
            Self::Pop => "POP",
            Self::MLoad => "MLOAD",
            Self::MStore => "MSTORE",
            Self::MStore8 => "MSTORE8",
            Self::SLoad => "SLOAD",
            Self::SStore => "SSTORE",
            Self::Jump => "JUMP",
            Self::JumpI => "JUMPI",
            Self::Pc => "PC",
            Self::MSize => "MSIZE",
            Self::Gas => "GAS",
            Self::JumpDest => "JUMPDEST",
            Self::Push(1) => "PUSH1",
            Self::Push(2) => "PUSH2",
            Self::Push(3) => "PUSH3",
            Self::Push(4) => "PUSH4",
            Self::Push(5) => "PUSH5",
            Self::Push(6) => "PUSH6",
            Self::Push(7) => "PUSH7",
            Self::Push(8) => "PUSH8",
            Self::Push(9) => "PUSH9",
            Self::Push(10) => "PUSH10",
            Self::Push(11) => "PUSH11",
            Self::Push(12) => "PUSH12",
            Self::Push(13) => "PUSH13",
            Self::Push(14) => "PUSH14",
            Self::Push(15) => "PUSH15",
            Self::Push(16) => "PUSH16",
            Self::Push(17) => "PUSH17",
            Self::Push(18) => "PUSH18",
            Self::Push(19) => "PUSH19",
            Self::Push(20) => "PUSH20",
            Self::Push(21) => "PUSH21",
            Self::Push(22) => "PUSH22",
            Self::Push(23) => "PUSH23",
            Self::Push(24) => "PUSH24",
            Self::Push(25) => "PUSH25",
            Self::Push(26) => "PUSH26",
            Self::Push(27) => "PUSH27",
            Self::Push(28) => "PUSH28",
            Self::Push(29) => "PUSH29",
            Self::Push(30) => "PUSH30",
            Self::Push(31) => "PUSH31",
            Self::Push(32) => "PUSH32",
            Self::Push(_) => "PUSH?",
            Self::Dup(1) => "DUP1",
            Self::Dup(2) => "DUP2",
            Self::Dup(3) => "DUP3",
            Self::Dup(4) => "DUP4",
            Self::Dup(5) => "DUP5",
            Self::Dup(6) => "DUP6",
            Self::Dup(7) => "DUP7",
            Self::Dup(8) => "DUP8",
            Self::Dup(9) => "DUP9",
            Self::Dup(10) => "DUP10",
            Self::Dup(11) => "DUP11",
            Self::Dup(12) => "DUP12",
            Self::Dup(13) => "DUP13",
            Self::Dup(14) => "DUP14",
            Self::Dup(15) => "DUP15",
            Self::Dup(16) => "DUP16",
            Self::Dup(_) => "DUP?",
            Self::Swap(1) => "SWAP1",
            Self::Swap(2) => "SWAP2",
            Self::Swap(3) => "SWAP3",
            Self::Swap(4) => "SWAP4",
            Self::Swap(5) => "SWAP5",
            Self::Swap(6) => "SWAP6",
            Self::Swap(7) => "SWAP7",
            Self::Swap(8) => "SWAP8",
            Self::Swap(9) => "SWAP9",
            Self::Swap(10) => "SWAP10",
            Self::Swap(11) => "SWAP11",
            Self::Swap(12) => "SWAP12",
            Self::Swap(13) => "SWAP13",
            Self::Swap(14) => "SWAP14",
            Self::Swap(15) => "SWAP15",
            Self::Swap(16) => "SWAP16",
            Self::Swap(_) => "SWAP?",
            Self::Return => "RETURN",
            Self::Revert => "REVERT",
        }
    }
}

impl fmt::Display for Opcode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_arithmetic_opcodes() {
        assert_eq!(Opcode::from_byte(0x00).unwrap(), Opcode::Stop);
        assert_eq!(Opcode::from_byte(0x01).unwrap(), Opcode::Add);
        assert_eq!(Opcode::from_byte(0x02).unwrap(), Opcode::Mul);
        assert_eq!(Opcode::from_byte(0x03).unwrap(), Opcode::Sub);
        assert_eq!(Opcode::from_byte(0x04).unwrap(), Opcode::Div);
        assert_eq!(Opcode::from_byte(0x06).unwrap(), Opcode::Mod);
    }

    #[test]
    fn decode_comparison_opcodes() {
        assert_eq!(Opcode::from_byte(0x10).unwrap(), Opcode::Lt);
        assert_eq!(Opcode::from_byte(0x11).unwrap(), Opcode::Gt);
        assert_eq!(Opcode::from_byte(0x14).unwrap(), Opcode::Eq);
        assert_eq!(Opcode::from_byte(0x15).unwrap(), Opcode::IsZero);
    }

    #[test]
    fn decode_push_range() {
        for n in 1..=32u8 {
            let byte = 0x60 + n - 1;
            assert_eq!(Opcode::from_byte(byte).unwrap(), Opcode::Push(n));
            assert_eq!(Opcode::Push(n).push_size(), n as usize);
        }
    }

    #[test]
    fn decode_dup_range() {
        for n in 1..=16u8 {
            let byte = 0x80 + n - 1;
            assert_eq!(Opcode::from_byte(byte).unwrap(), Opcode::Dup(n));
        }
    }

    #[test]
    fn decode_swap_range() {
        for n in 1..=16u8 {
            let byte = 0x90 + n - 1;
            assert_eq!(Opcode::from_byte(byte).unwrap(), Opcode::Swap(n));
        }
    }

    #[test]
    fn decode_invalid_opcode() {
        assert_eq!(
            Opcode::from_byte(0xfe),
            Err(EvmError::InvalidOpcode { opcode: 0xfe })
        );
    }

    #[test]
    fn roundtrip_to_byte() {
        let opcodes = [
            Opcode::Stop,
            Opcode::Add,
            Opcode::Mul,
            Opcode::Push(1),
            Opcode::Push(32),
            Opcode::Dup(1),
            Opcode::Dup(16),
            Opcode::Swap(1),
            Opcode::Swap(16),
            Opcode::Return,
            Opcode::Revert,
        ];
        for op in opcodes {
            assert_eq!(Opcode::from_byte(op.to_byte()).unwrap(), op);
        }
    }

    #[test]
    fn opcode_names() {
        assert_eq!(Opcode::Add.name(), "ADD");
        assert_eq!(Opcode::Push(1).name(), "PUSH1");
        assert_eq!(Opcode::Push(32).name(), "PUSH32");
        assert_eq!(Opcode::Dup(1).name(), "DUP1");
        assert_eq!(Opcode::Swap(16).name(), "SWAP16");
    }

    #[test]
    fn non_push_has_zero_push_size() {
        assert_eq!(Opcode::Add.push_size(), 0);
        assert_eq!(Opcode::Stop.push_size(), 0);
        assert_eq!(Opcode::Dup(1).push_size(), 0);
    }
}
