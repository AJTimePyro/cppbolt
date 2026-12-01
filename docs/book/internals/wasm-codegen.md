# WebAssembly Code Generation Internals

The code generation stage lowers the typed AST and semantic symbol table directly into WebAssembly binary sections, implemented across `src/codegen/` and encoded by `src/wasm/`.

---

## 1. Role in the Pipeline

1. **Direct AST-to-Wasm Lowering**: As established in [ADR 0002](../adr/0002-direct-wasm.md) and [Architecture](architecture.md), `cppbolt` does not translate AST nodes into an intermediate representation (IR) or execute bytecode optimization passes. It walks the typed AST and writes WebAssembly opcodes directly into byte buffers.
2. **Function Frame Management**: Allocates checked local stack slots, emits prologue stack overflow checks, and coordinates RAII destructor calls before every function return point (`src/codegen/function_context.rs`).
3. **Fixed-Width LEB128 Patching**: Because the final stack frame size is only known after traversing the entire function body, prologues and epilogues emit 5-byte fixed-width LEB128 placeholders that are patched in place after body lowering.
4. **Binary Section Assembly**: Packs types, imports, functions, tables, memory, globals, exports, elements, code bodies, and data segments into the standard WebAssembly binary module format (`src/wasm/module.rs`).
5. **List Initialization Lowering**: Emits zero-fill stores for empty braces (`{}`), lowers aggregate field, base subobject, and brace-elided array/subaggregate stores across local and global scopes (`src/codegen/stmt_var_init.rs`, `src/codegen/function_global_init.rs`), allocates frame slots for typed temporaries (`Type{args...}.member()`), and generates loops for dynamic array initialization (`new T[n]{...}`) in `src/codegen/expr_new_array.rs` to value-initialize trailing elements. Allocating dynamic arrays place the count cookie at the allocation result and size the header to `max(4, alignof(T))`, so the first element meets the type's alignment. The compiler-generated count cookie is written only for allocating array forms; standard non-allocating placement array new (CWG 2382) has no array allocation overhead, uses the supplied storage, keeps the element count in a frame slot for construction and exception cleanup, and returns the supplied pointer unchanged. Both forms share the array construction loop; a `try_table` guard destroys completed elements in reverse order and, for allocating arrays, frees the original allocation result when an element constructor throws. Externally owned non-allocating placement storage is not freed. A null result from `new (std::nothrow) T[n]` leaves a null pointer and constructs no elements, and class-specific allocation and deallocation functions are selected by class-scope lookup.
6. **Bulk Memory Operations**: Lowers struct byte copies to `memory.copy` (`0xFC 0x0A`) and scalar array zero-initialization to `memory.fill` (`0xFC 0x0B`), eliminating repetitive unrolled load/store instructions and closure monomorphization. Emitted binaries require host WebAssembly runtime support for the bulk memory operations proposal (standard in modern browsers and Node.js >= 12).
7. **Native Exception Unwinding and Typed Catch Matching**: Wraps throwing and calling functions in a WebAssembly `try_table (catch_all_ref $unwind)` block. Emits dynamic liveness bitmask operations (`cleanup_mask_local: i64`) to track object construction, destroying active locals, parameters, and temporaries in reverse construction order during unwinding (`src/codegen/unwind.rs`). Encloses constructor initializers in function-try-block handlers to unwind completed subobjects if an initializer throws (`src/codegen/function.rs`, `src/codegen/stmt_try.rs`). Allocates heap exception objects with metadata headers (type ID, destructor vtable index, flags, size), carrying the pointer over WebAssembly tag 0. Emits dynamic catch dispatch blocks evaluating `__cppbolt_can_catch` for exact matches, collision-free bitfield-encoded pointer type IDs, ISO C++17 multi-level pointer qualification conversions, void and nullptr pointer matches, and derived-to-base subobject offsets (`src/codegen/exception_can_catch.rs`). Binds catch parameters by reference (with in-place mutation) or by value (copy constructor or byte copy), invokes exception object destructors on normal, return, break, or continue exits, and propagates unmatched exceptions to outer try blocks (`src/codegen/stmt_try.rs`, `src/codegen/stmt_try_param.rs`, `src/codegen/stmt_throw.rs`). Lowers catch-all (`catch (...)`) clauses to capture any exception, and guards conditional temporary cleanups on both normal and unwinding exit paths (`src/codegen/raii.rs`).

---

## 2. Key Data Structures

- `Codegen<'a>`: The top-level code generator state:
  - `sema: &'a Sema`: Reference to verified semantic layouts and symbols.
  - `module: WasmModule`: The in-memory WebAssembly module.
  - `string_table: HashMap<String, u32>`: Interned string literal offsets.
  - `next_data_offset: u32`: Allocation pointer for static data starting at `DATA_BASE`.
  - `func_indices: HashMap<String, u32>`: Function indices for direct calls.
  - `vtable_offsets: HashMap<String, u32>`: Vtable offsets in static linear memory.
- `FunctionContext`: Per-function lowering state:
  - `fp_local: u32`: Local variable holding the frame pointer.
  - `scratch1..2, scratch_i64, scratch_f64`: Reserved Wasm locals for temporary operand staging.
  - `var_offsets: HashMap<String, u32>`: Byte offsets from the frame pointer for each local variable.
  - `frame_size: i32`: Computed total frame size.
  - `frame_size_patches: Vec<usize>`: Byte offsets in the code buffer requiring 5-byte LEB128 frame size patching.
  - `cleanup_mask_local: u32`: Local variable holding the 64-bit cleanup bitmask for exception unwinding.
  - `exnref_local: u32`: Base local variable index for allocated `exnref` values across nested catch blocks.
  - `scope_objects: Vec<Vec<(String, Type, u32, Option<usize>)>>`: Active objects requiring RAII destruction at block/function exits.
- `WasmModule`: In-memory representation of WebAssembly sections before serialization.

---

## 3. Function Frame Protocol & LEB128 Patching

Each generated function follows a strict stack frame protocol:

```text
       Call Entry
           │
           ▼
[1. Prologue]
    - Read global stack pointer (global 0)
    - Check: new_sp < GUARD_PAGE_END (64 KiB)? -> unreachable trap
    - Decrement global stack pointer by frame_size
    - Set local fp = new_sp
           │
           ▼
[2. Function Body]
    - Lower expressions & statements
    - Allocate locals at [fp + offset]
    - Register RAII destructors
           │
           ▼
[3. Epilogue / Return]
    - Run active destructors in reverse construction order
    - Restore global stack pointer = fp + frame_size
    - Return value
```

### The 5-Byte LEB128 Placeholder Technique
Because the total frame size is only known after all nested blocks and temporaries in a function are compiled, the prologue and epilogue emit a fixed 5-byte LEB128 placeholder:

```rust
// In FunctionContext::emit_frame_size
code.push(OP_I32_CONST); // 0x41
self.frame_size_patches.push(code.len());
code.extend_from_slice(&[0x80, 0x80, 0x80, 0x80, 0x00]);
```

Once the body completes and `self.frame_size` is calculated, `FunctionContext::patch_frame_sizes` overwrites the 5 bytes with the true value padded with continuation bits. This guarantees that code offsets and branch destinations never shift during compilation.

---

## 4. Real Input & WebAssembly Opcode Output Example

Taken from `tests/c_basics/types/arithmetic.cpp`:

### Input C++ Source
```cpp
int main() {
    int a = 10 + 20;
    return a;
}
```

### Emitted WebAssembly Instructions (WAT equivalent)
```wat
(func $main (result i32)
  (local $fp i32)
  (local $scratch1 i32)
  (local $scratch2 i32)
  (local $scratch_i64 i64)
  (local $scratch_f64 f64)
  (local $scratch_f32 f32)
  (local $ret_i32 i32)
  (local $ret_i64 i64)
  (local $ret_f64 f64)

  ;; Prologue: allocate 16-byte aligned frame
  global.get 0
  i32.const 16
  i32.sub
  local.tee $fp
  global.set 0

  ;; Guard check
  local.get $fp
  i32.const 65536
  i32.lt_u
  if
    unreachable
  end

  ;; int a = 10 + 20; (store at [fp + 0])
  local.get $fp
  i32.const 0
  i32.add
  i32.const 10
  i32.const 20
  i32.add
  i32.store offset=0

  ;; return a; (load from [fp + 0])
  local.get $fp
  i32.const 0
  i32.add
  i32.load offset=0
  local.set $ret_i32

  ;; Epilogue: restore stack pointer
  global.get 0
  i32.const 16
  i32.add
  global.set 0

  local.get $ret_i32
  return
)
```

## 5. Overloaded Operator Calls

An overloaded binary operator lowers to an ordinary function call. The callee
is resolved from the declared signature: member operators on the left operand
first, then free operators by source name, then hidden friends found by ADL on
the class-valued operands (`src/codegen/expr_binary_operator.rs`,
`src/codegen/function_lookup.rs`).

Type queries share this lookup. A hidden friend is registered only under its
mangled name and its enclosing class, so a source-name lookup alone finds the
runtime builtin fallback and reports a scalar result. That wrong result type
corrupts initialization and the call ABI for class-valued returns.

The operand expressions travel with the lookup. Reference binding ranks a
prvalue against an rvalue-reference parameter and an lvalue against a mutable
reference; ranking from types alone treats every operand as an lvalue and
selects the wrong overload. Type queries and call emission use the same
operands so both agree on the selected function.
