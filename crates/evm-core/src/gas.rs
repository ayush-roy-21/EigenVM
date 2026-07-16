//! Gas metering for the Minimal EVM.
//!
//! Implements per-opcode base gas costs from the Ethereum Yellow Paper (Appendix G)
//! and dynamic memory expansion costs. The `GasTracker` struct manages the gas
//! budget for an execution, halting cleanly when gas is exhausted.

use crate::error::{EvmError, Result};
use crate::opcode::Opcode;

/// Tracks gas consumption during EVM execution.
///
/// All gas-consuming operations must go through `consume()`, which returns
/// `Err(EvmError::OutOfGas)` if insufficient gas remains.
#[derive(Debug, Clone)]
pub struct GasTracker {
    /// Gas remaining in the current execution.
    remaining: u64,
    /// Total gas consumed so far.
    used: u64,
    /// Original gas limit for reporting.
    limit: u64,
}

impl GasTracker {
    /// Creates a new gas tracker with the given limit.
    pub fn new(gas_limit: u64) -> Self {
        Self {
            remaining: gas_limit,
            used: 0,
            limit: gas_limit,
        }
    }

    /// Consumes `amount` gas units. Returns `OutOfGas` if insufficient.
    pub fn consume(&mut self, amount: u64) -> Result<()> {
        if amount > self.remaining {
            return Err(EvmError::OutOfGas {
                needed: amount,
                remaining: self.remaining,
            });
        }
        self.remaining -= amount;
        self.used += amount;
        Ok(())
    }

    /// Returns the amount of gas remaining.
    pub fn remaining(&self) -> u64 {
        self.remaining
    }

    /// Returns the total gas consumed so far.
    pub fn used(&self) -> u64 {
        self.used
    }

    /// Returns the original gas limit.
    pub fn limit(&self) -> u64 {
        self.limit
    }
}

/// Returns the base (static) gas cost for an opcode.
///
/// These costs come from the Ethereum Yellow Paper Appendix G.
/// Dynamic costs (memory expansion, SSTORE) are calculated separately.
pub fn base_gas_cost(opcode: &Opcode) -> u64 {
    match opcode {
        // W_zero: 0 gas
        Opcode::Stop => 0,
        Opcode::Return => 0,
        Opcode::Revert => 0,

        // W_jumpdest: 1 gas
        Opcode::JumpDest => 1,

        // W_base: 2 gas
        Opcode::Pop => 2,
        Opcode::Pc => 2,
        Opcode::MSize => 2,
        Opcode::Gas => 2,

        // W_verylow: 3 gas
        Opcode::Add => 3,
        Opcode::Sub => 3,
        Opcode::Lt => 3,
        Opcode::Gt => 3,
        Opcode::Eq => 3,
        Opcode::IsZero => 3,
        Opcode::And => 3,
        Opcode::Or => 3,
        Opcode::Xor => 3,
        Opcode::Not => 3,
        Opcode::Push(_) => 3,
        Opcode::Dup(_) => 3,
        Opcode::Swap(_) => 3,
        Opcode::MLoad => 3,   // + dynamic memory expansion
        Opcode::MStore => 3,  // + dynamic memory expansion
        Opcode::MStore8 => 3, // + dynamic memory expansion

        // W_low: 5 gas
        Opcode::Mul => 5,
        Opcode::Div => 5,
        Opcode::Mod => 5,

        // W_mid: 8 gas
        Opcode::Jump => 8,

        // W_high: 10 gas
        Opcode::JumpI => 10,

        // Storage operations (simplified — ignoring warm/cold access lists)
        Opcode::SLoad => 2100,   // Cold SLOAD cost
        Opcode::SStore => 2200,  // Base SSTORE cost; dynamic cost added separately
    }
}

/// Computes the dynamic SSTORE gas cost based on current and new values.
///
/// Simplified model (not full EIP-2200/EIP-3529):
/// - Setting a zero slot to non-zero: 20,000 gas
/// - Modifying a non-zero slot: 2,900 gas
/// - Setting to same value (no-op): 100 gas
pub fn sstore_dynamic_cost(current_value: &ruint::aliases::U256, new_value: &ruint::aliases::U256) -> u64 {
    if current_value == new_value {
        // No-op — warm access only
        100
    } else if *current_value == ruint::aliases::U256::ZERO {
        // Setting a fresh slot
        20_000
    } else {
        // Modifying an existing slot
        2_900
    }
}

/// Calculates the gas cost of memory at a given word count safely.
///
/// Yellow Paper formula: `cost = G_memory * words + words² / 512`
/// where G_memory = 3. Returns `None` on overflow.
pub fn memory_gas_cost(word_count: usize) -> Option<u64> {
    let w = word_count as u64;
    let linear = w.checked_mul(3)?;
    let quad = w.checked_mul(w)?.checked_div(512)?;
    linear.checked_add(quad)
}

/// Calculates the *additional* gas required to expand memory to the new size safely.
///
/// Returns `Some(0)` if no expansion is needed, or `None` on overflow.
pub fn memory_expansion_gas(current_word_count: usize, new_word_count: usize) -> Option<u64> {
    if new_word_count <= current_word_count {
        return Some(0);
    }
    let new_cost = memory_gas_cost(new_word_count)?;
    let current_cost = memory_gas_cost(current_word_count)?;
    new_cost.checked_sub(current_cost)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ruint::aliases::U256;

    #[test]
    fn gas_tracker_consume() {
        let mut tracker = GasTracker::new(100);
        assert_eq!(tracker.remaining(), 100);
        assert_eq!(tracker.used(), 0);

        tracker.consume(30).unwrap();
        assert_eq!(tracker.remaining(), 70);
        assert_eq!(tracker.used(), 30);
    }

    #[test]
    fn gas_tracker_out_of_gas() {
        let mut tracker = GasTracker::new(10);
        assert_eq!(
            tracker.consume(11),
            Err(EvmError::OutOfGas {
                needed: 11,
                remaining: 10
            })
        );
        // Gas should not be consumed on failure
        assert_eq!(tracker.remaining(), 10);
    }

    #[test]
    fn gas_tracker_exact_consumption() {
        let mut tracker = GasTracker::new(10);
        tracker.consume(10).unwrap();
        assert_eq!(tracker.remaining(), 0);
        assert_eq!(
            tracker.consume(1),
            Err(EvmError::OutOfGas {
                needed: 1,
                remaining: 0
            })
        );
    }

    #[test]
    fn base_costs_arithmetic() {
        assert_eq!(base_gas_cost(&Opcode::Add), 3);
        assert_eq!(base_gas_cost(&Opcode::Mul), 5);
        assert_eq!(base_gas_cost(&Opcode::Div), 5);
    }

    #[test]
    fn base_costs_stack() {
        assert_eq!(base_gas_cost(&Opcode::Pop), 2);
        assert_eq!(base_gas_cost(&Opcode::Push(1)), 3);
        assert_eq!(base_gas_cost(&Opcode::Push(32)), 3);
        assert_eq!(base_gas_cost(&Opcode::Dup(1)), 3);
        assert_eq!(base_gas_cost(&Opcode::Swap(1)), 3);
    }

    #[test]
    fn base_costs_control_flow() {
        assert_eq!(base_gas_cost(&Opcode::Jump), 8);
        assert_eq!(base_gas_cost(&Opcode::JumpI), 10);
        assert_eq!(base_gas_cost(&Opcode::JumpDest), 1);
    }

    #[test]
    fn base_costs_storage() {
        assert_eq!(base_gas_cost(&Opcode::SLoad), 2100);
        assert_eq!(base_gas_cost(&Opcode::SStore), 2200);
    }

    #[test]
    fn sstore_cost_no_change() {
        let cost = sstore_dynamic_cost(&U256::from(42), &U256::from(42));
        assert_eq!(cost, 100);
    }

    #[test]
    fn sstore_cost_zero_to_nonzero() {
        let cost = sstore_dynamic_cost(&U256::ZERO, &U256::from(42));
        assert_eq!(cost, 20_000);
    }

    #[test]
    fn sstore_cost_nonzero_to_different() {
        let cost = sstore_dynamic_cost(&U256::from(1), &U256::from(2));
        assert_eq!(cost, 2_900);
    }

    #[test]
    fn memory_gas_formula() {
        assert_eq!(memory_gas_cost(0), Some(0));
        assert_eq!(memory_gas_cost(1), Some(3)); // 3*1 + 1/512 = 3
        assert_eq!(memory_gas_cost(2), Some(6)); // 3*2 + 4/512 = 6
    }

    #[test]
    fn memory_expansion_gas_calc() {
        assert_eq!(memory_expansion_gas(0, 1), Some(3));
        assert_eq!(memory_expansion_gas(1, 2), Some(3));
        assert_eq!(memory_expansion_gas(1, 1), Some(0)); // no expansion
    }
}
