use evm_core::Interpreter;
use serde::Serialize;
use wasm_bindgen::prelude::*;


/// Metadata for a preset contract example.
#[derive(Debug, Clone, Serialize)]
pub struct PresetContract {
    pub name: String,
    pub description: String,
    pub bytecode: String,
    pub default_gas: u64,
}

/// Run raw EVM bytecode with a specified gas limit and return the execution result.
#[wasm_bindgen]
pub fn run_bytecode(hex_code: &str, gas_limit: u64) -> Result<JsValue, JsValue> {
    // 1. Clean hex string input
    let clean_hex = hex_code
        .trim()
        .strip_prefix("0x")
        .or_else(|| hex_code.trim().strip_prefix("0X"))
        .unwrap_or(hex_code.trim())
        .replace([' ', '\n', '\r', '\t'], "");

    if clean_hex.is_empty() {
        return Err(JsValue::from_str("Error: Provided bytecode is empty."));
    }

    // 2. Decode hex into u8 vector
    let bytecode = match hex_decode(&clean_hex) {
        Ok(bytes) => bytes,
        Err(err) => {
            return Err(JsValue::from_str(&format!(
                "Error decoding hex bytecode: {}",
                err
            )))
        }
    };

    // 3. Initialize interpreter and run
    let mut interpreter = Interpreter::new(bytecode, gas_limit);
    interpreter.set_tracing(true);
    let result = interpreter.run();

    // 4. Serialize ExecutionResult to JsValue
    serde_wasm_bindgen::to_value(&result)
        .map_err(|e| JsValue::from_str(&format!("Serialization error: {}", e)))
}

/// Get a list of curated preset contract examples for the live browser demo.
#[wasm_bindgen]
pub fn get_preset_contracts() -> Result<JsValue, JsValue> {
    let presets = vec![
        PresetContract {
            name: "Counter Contract (Storage Increment)".to_string(),
            description: "Loads slot 0 from storage, adds 1, stores back to slot 0, and stops."
                .to_string(),
            bytecode: "60005460010160005500".to_string(),
            default_gas: 1_000_000,
        },
        PresetContract {
            name: "Fibonacci Sequence Loop".to_string(),
            description: "Computes Fibonacci numbers iteratively on the stack using DUP, SWAP, and JUMPI loop."
                .to_string(),
            bytecode: "600160015b81810190829150600d56".to_string(),
            default_gas: 50_000,
        },
        PresetContract {
            name: "Memory Store & Load".to_string(),
            description: "Stores 0x42 into word-aligned memory at offset 0x00, loads it back onto the stack, and stops."
                .to_string(),
            bytecode: "604260005260005100".to_string(),
            default_gas: 100_000,
        },
        PresetContract {
            name: "Conditional Branching (JUMPI)".to_string(),
            description: "Pushes 1 (true) and tests JUMPI to target 0x08. Skips invalid instructions if jump succeeds."
                .to_string(),
            bytecode: "6008600157fe00fe5b609900".to_string(),
            default_gas: 100_000,
        },
        PresetContract {
            name: "Revert Handling with Error Data".to_string(),
            description: "Stores error code 0xDEADBEEF in memory and executes REVERT with offset and length."
                .to_string(),
            bytecode: "63deadbeef6000526004601cfd".to_string(),
            default_gas: 100_000,
        },
        PresetContract {
            name: "Out of Gas Simulation".to_string(),
            description: "An infinite loop (`5b600056`) that repeatedly jumps to instruction 0 until all gas is exhausted."
                .to_string(),
            bytecode: "5b600056".to_string(),
            default_gas: 1_000,
        },
    ];

    serde_wasm_bindgen::to_value(&presets)
        .map_err(|e| JsValue::from_str(&format!("Serialization error: {}", e)))
}

/// Minimal hex decoder helper to avoid adding another crate dependency if not needed,
/// or handling hex strings directly.
fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
    if !s.len().is_multiple_of(2) {
        return Err("Hex string has odd length".to_string());
    }
    let mut bytes = Vec::with_capacity(s.len() / 2);
    for i in (0..s.len()).step_by(2) {
        let byte_str = &s[i..i + 2];
        let byte = u8::from_str_radix(byte_str, 16)
            .map_err(|_| format!("Invalid hex characters at index {}: '{}'", i, byte_str))?;
        bytes.push(byte);
    }
    Ok(bytes)
}
