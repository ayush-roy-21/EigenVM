use clap::Parser;
use evm_core::Interpreter;
use std::fs;
use std::io::{self, Write};
use std::process::ExitCode;

/// Minimal EVM Bytecode Interpreter CLI
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Cli {
    /// Raw bytecode hex string to execute (with or without '0x' prefix)
    #[arg(value_name = "BYTECODE")]
    bytecode: Option<String>,

    /// Read bytecode hex from a file path
    #[arg(short, long, value_name = "FILE")]
    file: Option<String>,

    /// Gas limit for execution
    #[arg(short, long, default_value_t = 1_000_000)]
    gas: u64,

    /// Suppress per-step execution trace output
    #[arg(long, default_value_t = false)]
    no_trace: bool,

    /// Include detailed memory and storage snapshots in output
    #[arg(short, long, default_value_t = false)]
    verbose: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    // 1. Obtain bytecode hex string either from positional arg or --file flag
    let hex_input = match (cli.bytecode, cli.file) {
        (Some(hex), None) => hex,
        (None, Some(path)) => match fs::read_to_string(&path) {
            Ok(content) => content,
            Err(e) => {
                eprintln!("Error reading file '{}': {}", path, e);
                return ExitCode::FAILURE;
            }
        },
        (Some(_), Some(_)) => {
            eprintln!("Error: Cannot specify both positional BYTECODE and --file flag.");
            return ExitCode::FAILURE;
        }
        (None, None) => {
            eprintln!("Error: Must specify either positional BYTECODE or --file <path>.");
            eprintln!("Try 'evm-cli --help' for more information.");
            return ExitCode::FAILURE;
        }
    };

    // 2. Clean and parse hex input
    let clean_hex = hex_input
        .trim()
        .strip_prefix("0x")
        .or_else(|| hex_input.trim().strip_prefix("0X"))
        .unwrap_or(hex_input.trim())
        .replace([' ', '\n', '\r', '\t'], "");

    if clean_hex.is_empty() {
        eprintln!("Error: Provided bytecode is empty.");
        return ExitCode::FAILURE;
    }

    let bytecode = match hex::decode(&clean_hex) {
        Ok(bytes) => bytes,
        Err(e) => {
            eprintln!("Error decoding hex bytecode: {}", e);
            return ExitCode::FAILURE;
        }
    };

    // 3. Initialize and run interpreter
    let mut interpreter = Interpreter::new(bytecode, cli.gas);
    interpreter.set_tracing(!cli.no_trace);
    let result = interpreter.run();

    // 4. Print Trace Table if enabled
    if !cli.no_trace && !result.trace.is_empty() {
        println!("\n=== EXECUTION TRACE ===");
        println!(
            "{:<5} | {:<6} | {:<10} | {:<13} | Stack (top -> bottom)",
            "Step", "PC", "Opcode", "Gas Remaining"
        );
        println!("{}", "-".repeat(70));

        for (step_idx, step) in result.trace.iter().enumerate() {
            let stack_str = if step.stack.is_empty() {
                "[]".to_string()
            } else {
                format!("[{}]", step.stack.join(", "))
            };

            println!(
                "{:<5} | 0x{:04x} | {:<10} | {:<13} | {}",
                step_idx, step.pc, step.opcode, step.gas_remaining, stack_str
            );

            if cli.verbose && step.memory_size > 0 {
                println!(
                    "      -> Memory Size: {} bytes ({} words)",
                    step.memory_size,
                    step.memory_size / 32
                );
            }
        }
        println!("{}", "-".repeat(70));
    }

    // 5. Print Summary / Final Result
    println!("\n=== EXECUTION SUMMARY ===");
    let status_str = if result.success {
        "SUCCESS (STOP / RETURN)"
    } else if let Some(ref err) = result.error {
        if err.contains("Revert") || !result.output.is_empty() && !result.success {
            "FAILURE (REVERT)"
        } else {
            "FAILURE (ERROR)"
        }
    } else if !result.output.is_empty() {
        "FAILURE (REVERT)"
    } else {
        "FAILURE"
    };

    println!("Status        : {}", status_str);
    if let Some(ref err) = result.error {
        println!("Error         : {}", err);
    }
    println!("Gas Limit     : {}", cli.gas);
    println!("Gas Used      : {}", result.gas_used);
    println!("Gas Remaining : {}", result.gas_remaining);

    if !result.output.is_empty() {
        println!("Return Output : {}", result.output);
    }

    if !result.storage.is_empty() {
        println!("\n=== FINAL STORAGE STATE ===");
        for (key, val) in &result.storage {
            println!("  {} => {}", key, val);
        }
    } else if cli.verbose {
        println!("\n=== FINAL STORAGE STATE ===");
        println!("  (Empty)");
    }

    println!();
    let _ = io::stdout().flush();

    if result.success {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
