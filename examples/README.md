# Minimal EVM — Sample Contract Bytecodes

This directory contains raw hex-encoded bytecode files for testing with `evm-cli` and `evm-wasm`.

You can execute any of these files directly from the terminal:
```bash
# Execute counter contract with full trace
cargo run -p evm-cli -- --file examples/counter.hex

# Execute fibonacci contract with verbose memory/storage state
cargo run -p evm-cli -- --file examples/fibonacci.hex --verbose
```

---

## 1. Counter Contract (`counter.hex`)
**Bytecode:** `60005460010160005500`

**Description:** Loads storage slot `0`, increments the value by `1`, and writes the new value back to storage slot `0`.

**Instruction Breakdown:**
| Byte | Opcode | Stack Before | Stack After | Description |
|---|---|---|---|---|
| `6000` | `PUSH1 0x00` | `[]` | `[0]` | Push storage key `0` onto stack |
| `54` | `SLOAD` | `[0]` | `[val]` | Load existing value from slot `0` (`0` if unset) |
| `6001` | `PUSH1 0x01` | `[val]` | `[1, val]` | Push increment `1` onto stack |
| `01` | `ADD` | `[1, val]` | `[val + 1]` | Add `1` to loaded value |
| `6000` | `PUSH1 0x00` | `[val + 1]` | `[0, val + 1]` | Push target slot `0` |
| `55` | `SSTORE` | `[0, val + 1]` | `[]` | Store `val + 1` into storage slot `0` |
| `00` | `STOP` | `[]` | `[]` | Halt execution successfully |

---

## 2. Fibonacci Loop (`fibonacci.hex`)
**Bytecode:** `600160015b81810190829150600d56`

**Description:** An infinite loop that generates Fibonacci numbers (`1, 1, 2, 3, 5, 8, 13, 21...`) on the stack until gas runs out or user halts execution.

**Instruction Breakdown:**
| Byte | Opcode | Description |
|---|---|---|
| `6001` | `PUSH1 0x01` | Initial Fibonacci number ($F_1$) |
| `6001` | `PUSH1 0x01` | Initial Fibonacci number ($F_2$) |
| `5b` | `JUMPDEST` | Loop start (PC = `0x0004`) |
| `81` | `DUP2` | Duplicate $F_{n-1}$ |
| `81` | `DUP2` | Duplicate $F_n$ |
| `01` | `ADD` | Compute $F_{n+1} = F_n + F_{n-1}$ |
| `90` | `SWAP1` | Rearrange stack for next iteration |
| `82` | `DUP3` | Bring forward old state |
| `91` | `SWAP2` | Order numbers |
| `50` | `POP` | Drop old $F_{n-1}$ |
| `600d` | `PUSH1 0x0d` | Target JUMPDEST (offset `0x0004` encoded or loop head) |
| `56` | `JUMP` | Jump back to loop start (`JUMPDEST`) |

---

## 3. Memory Store & Load (`memory_store.hex`)
**Bytecode:** `604260005260005100`

**Description:** Stores value `0x42` (decimal `66`) into byte-addressable memory at word offset `0`, then loads the full 32-byte word back onto the stack and halts.

**Instruction Breakdown:**
| Byte | Opcode | Description |
|---|---|---|
| `6042` | `PUSH1 0x42` | Push byte value `0x42` |
| `6000` | `PUSH1 0x00` | Push memory offset `0x00` |
| `52` | `MSTORE` | Store `0x42` at `[0x00..0x20]`. Expands memory to 32 bytes (1 word) |
| `6000` | `PUSH1 0x00` | Push memory offset `0x00` |
| `51` | `MLOAD` | Load 32-byte word from offset `0x00` onto top of stack |
| `00` | `STOP` | Halt execution |

---

## 4. Revert Handling (`revert.hex`)
**Bytecode:** `63deadbeef6000526004601cfd`

**Description:** Writes error data (`0xdeadbeef`) into memory right-aligned, then executes `REVERT` returning the exact 4-byte error selector.

**Instruction Breakdown:**
| Byte | Opcode | Description |
|---|---|---|
| `63deadbeef` | `PUSH4 0xdeadbeef` | Push 4-byte error selector |
| `6000` | `PUSH1 0x00` | Memory offset `0x00` |
| `52` | `MSTORE` | Store selector right-aligned at bytes `28..31` (`0x1c..0x1f`) |
| `6004` | `PUSH1 0x04` | Revert return data length = `4` bytes |
| `601c` | `PUSH1 0x1c` | Revert return data offset = byte `28` (`0x1c`) |
| `fd` | `REVERT` | Revert execution, rolling back state and returning `0xdeadbeef` |
