# Minimal EVM in Rust — WebAssembly-Powered Bytecode Interpreter

[![Rust](https://img.shields.io/badge/language-Rust-orange.svg)](https://www.rust-lang.org/)
[![WebAssembly](https://img.shields.io/badge/target-WASM-blue.svg)](https://webassembly.org/)
[![Live Demo](https://img.shields.io/badge/Live%20Demo-WASM%20Engine-blueviolet.svg)](https://ayush-roy-21.github.io/EigenVM/)
[![Status](https://img.shields.io/badge/status-Production%20Ready-brightgreen.svg)]()
[![Tests](https://img.shields.io/badge/tests-94%20passing-success.svg)]()

> **🌐 Live Interactive Demo:** [https://ayush-roy-21.github.io/EigenVM/](https://ayush-roy-21.github.io/EigenVM/)    
> **Author:** Ayush Roy
> ## Demo Video
Watch the walkthrough here: 


https://github.com/user-attachments/assets/940f0be1-516e-44eb-bd63-0ccd14863a48


> **Scope:** A minimal, deterministic, from-scratch Ethereum Virtual Machine (EVM) bytecode interpreter written in Rust, complete with gas accounting, storage/memory/stack state management, a rich CLI, and a high-aesthetic live WebAssembly browser engine.

---

## 📌 Executive Summary

This project implements a clean, production-grade subset of the Ethereum Virtual Machine (EVM) from first principles in Rust. Rather than relying on external EVM libraries (like `revm` or `evmone`), every fundamental primitive—opcode decoding, 256-bit arithmetic, word-aligned byte memory, key-value storage, and non-linear dynamic gas accounting—is built from scratch.

To demonstrate both **low-level systems rigor** and **high-level product execution**, the core engine is compiled to WebAssembly (`wasm32-unknown-unknown`) and paired with an interactive, rich single-page web debugger.

---

## 🏗 Architecture & Workspace Layout

The project is structured as a modular Cargo workspace ensuring strict separation between state execution, terminal presentation, and browser bindings:

```
Minimal EVM/
├── Cargo.toml                  # Workspace definition
├── crates/
│   ├── evm-core/               # Pure-Rust EVM interpreter kernel (no std dependencies required)
│   │   ├── src/
│   │   │   ├── error.rs        # Typed EvmError enum (StackOverflow, OutOfGas, InvalidJump, etc.)
│   │   │   ├── opcode.rs       # Opcode enum & single-byte / immediate decoding
│   │   │   ├── stack.rs        # 1024-word limit 256-bit LIFO stack
│   │   │   ├── memory.rs       # Byte-addressable, word-aligned expandable memory
│   │   │   ├── storage.rs      # Persistent key-value 256-bit storage map
│   │   │   ├── gas.rs          # Gas table & dynamic memory/SSTORE cost tracking
│   │   │   └── interpreter.rs  # Fetch-decode-execute loop & execution trace generation
│   │   └── tests/              # Comprehensive unit and integration test suites (94 tests)
│   ├── evm-cli/                # Command-line interface with clap argument parsing
│   │   └── src/main.rs         # Supports raw hex (--code), file execution (--file), & tracing
│   └── evm-wasm/               # WebAssembly JS bindings via wasm-bindgen
│       └── src/lib.rs          # Exports run_bytecode and get_preset_contracts to JS
├── demo/                       # Interactive browser SPA (HTML / Vanilla CSS / ES Module JS)
│   ├── index.html              # Responsive glassmorphic UI & trace table
│   ├── style.css               # Modern dark-mode aesthetics with micro-animations
│   ├── app.js                  # Step-by-step debugger & live stack/storage visualizer
│   └── pkg/                    # Compiled WebAssembly bundle (evm_wasm_bg.wasm ~105 KB)
└── examples/                   # Documented sample contract bytecodes (.hex files)
```

---

## ⚡ Key Engineering Decisions & Highlights

1. **Exact 256-bit Word Arithmetic (`ruint`)**  
   The EVM natively operates on 32-byte (256-bit) unsigned integers. We leverage `ruint::Uint<256, 4>` (`U256`) as our canonical word type. This provides zero-overhead, stack-allocated 256-bit operations with exact modular arithmetic behavior without heap allocation penalties.

2. **Deterministic & Zero-Panic Error Propagation**  
   The `Interpreter` execution loop uses Rust's `Result<ExecutionResult, EvmError>` pattern everywhere. All edge cases—stack underflows/overflows, invalid jumps (`JUMP` to a non-`JUMPDEST` or out of bounds), division by zero (`DIV`/`MOD` yield `0` per EVM spec), out-of-gas conditions, and memory boundaries—are explicitly handled without `panic!()`.

3. **Exact Dynamic Memory Expansion Gas Accounting**  
   In real EVM execution, touching memory beyond currently allocated bounds costs gas quadratically. We implement exact EIP-specified memory expansion cost formula:
   $$\text{Memory Gas}(w) = 3w + \left\lfloor \frac{w^2}{512} \right\rfloor$$
   where $w$ is the highest word index accessed ($\lceil \text{bytes} / 32 \rceil$).

4. **Simplified Storage Gas Modeling**  
   `SSTORE` operations track dynamic slot state transitions: setting a zero slot to a non-zero value (`0 -> N`) charges `20,000` gas (`G_SSET`), modifying an already non-zero slot charges `2,900` gas (`G_SRESET`), and setting a slot to its existing value (no-op) charges `100` gas (`G_WARMACCESS`). This provides a clean, simplified model inspired by EIP-2200 and EIP-3529 without full warm/cold access list overhead.

5. **Full Step-by-Step Execution Tracing**  
   During execution, the engine emits a vector of `TraceStep` snapshots containing `(pc, opcode, gas_remaining, stack_snapshot, memory_size)`. This enables granular debugging in the CLI and powers our interactive web debugger.

---

## 🚀 Getting Started & Usage Guide

### Prerequisites
- **Rust Toolchain**: `1.75+` (with `cargo`)
- *(Optional)* `wasm-bindgen-cli` (if re-compiling WASM bindings from scratch)
- *(Optional)* Python 3 or Node (`serve`) to run the browser demo locally

### 1. Build and Run Tests across Workspace
To run the full test suite (`94 passing unit & integration tests` across all opcodes, stack boundaries, memory expansion, and out-of-gas scenarios):

```bash
cargo test --workspace
```

### 2. Run the Command-Line Engine (`evm-cli`)
Execute bytecode strings directly via `--code` or from files (`--file`):

```bash
# Execute inline bytecode (PUSH1 1 PUSH1 2 ADD STOP)
cargo run -p evm-cli -- --code 600160020100

# Execute a sample contract file with custom gas limit
cargo run -p evm-cli -- --file examples/counter.hex --gas 100000

# Run with verbose memory and storage inspection
cargo run -p evm-cli -- --file examples/fibonacci.hex --verbose
```

**CLI Arguments:**
- `-c, --code <HEX>`: Raw hex-encoded bytecode string (e.g. `6042600052...`).
- `-f, --file <PATH>`: Path to a file containing hex bytecode.
- `-g, --gas <LIMIT>`: Initial gas limit (default: `1,000,000`).
- `--no-trace`: Suppress instruction-by-instruction trace table output.
- `-v, --verbose`: Print final stack, memory contents (hex dump), and storage state.

### 3. Launch the Live WebAssembly Browser Engine (`demo/`)
Our compiled WebAssembly binary (`demo/pkg/`) runs directly in any modern browser at near-native speed.

👉 **[Launch Live Online Debugger & Engine](https://ayush-roy-21.github.io/EigenVM/)**

To run the interactive debugger locally on your machine instead:
```bash
# Start a simple local HTTP server from project root
python -m http.server 8080 --directory demo
```
Open [http://localhost:8080](http://localhost:8080) in your browser!

**Features in Browser Demo:**
- **Curated Presets**: Instant load of Counter, Fibonacci loop, Memory Store, Branching, Revert, and Out of Gas simulations.
- **Interactive Step-by-Step Stepper**: Step forward/backward or play through each instruction (`Step 1 of 7`).
- **Live Visualizers**: Real-time visualization of 256-bit stack words and persistent storage key-value pairs as each opcode executes!

---

## 📜 Supported Opcodes Reference Table

| Category | Opcodes Supported | Hex Range | Description |
|---|---|---|---|
| **Stop & Arithmetic** | `STOP`, `ADD`, `MUL`, `SUB`, `DIV`, `MOD` | `0x00 – 0x06` | Basic 256-bit arithmetic (with EVM zero-div semantics) |
| **Comparison & Bitwise** | `LT`, `GT`, `EQ`, `ISZERO`, `AND`, `OR`, `XOR`, `NOT` | `0x10 – 0x19` | Condition evaluation and bitwise masking |
| **Environment & State** | `PC`, `MSIZE`, `GAS` | `0x58 – 0x5a` | Program counter, memory size words, remaining gas |
| **Control Flow** | `JUMP`, `JUMPI`, `JUMPDEST` | `0x56 – 0x5b` | Unconditional/conditional jumps with `JUMPDEST` validation |
| **Memory Access** | `MLOAD`, `MSTORE`, `MSTORE8` | `0x51 – 0x53` | 32-byte and 1-byte memory access with dynamic expansion gas |
| **Storage Map** | `SLOAD`, `SSTORE` | `0x54 – 0x55` | Persistent key-value storage with EIP-2929 gas modeling |
| **Stack Push** | `PUSH1 – PUSH32` | `0x60 – 0x7f` | Push 1 to 32 byte immediate operands onto stack |
| **Stack Manipulation**| `POP`, `DUP1 – DUP16`, `SWAP1 – SWAP16` | `0x50, 0x80 – 0x9f` | Stack item duplication, swapping, and popping |
| **Termination** | `RETURN`, `REVERT`, `INVALID` | `0xf3, 0xfd, 0xfe` | State commit (`RETURN`), state rollback (`REVERT`), or abort |

---

## 🧪 Verification & Quality Assurance

- **Zero Clippy Warnings**: All crates (`evm-core`, `evm-cli`, `evm-wasm`) clean under `cargo clippy --workspace --all-targets`.
- **Exhaustive Unit Tests**: Each opcode family has dedicated boundary and overflow tests (`test_stack_overflow`, `test_stack_underflow`, `test_memory_expansion_gas`, `test_invalid_jump`, `test_revert`).
- **Memory Safety**: No `unsafe` Rust code blocks in `evm-core` or `evm-cli`.

---

## 📄 License
This project is submitted as an open-source evaluation artifact by Ayush Roy. Licensed under MIT.
