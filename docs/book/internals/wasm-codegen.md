# WebAssembly Code Generation Internals

The code generation stage lowers the typed AST and semantic symbol table directly into WebAssembly binary sections, implemented across `src/codegen/` and encoded by `src/wasm/`.

---

## 1. Role in the Pipeline

1. **Direct AST-to-Wasm Lowering**: As established in [ADR 0002](../adr/0002-direct-wasm.md) and [Architecture](architecture.md), `cppbolt` does not translate AST nodes into an intermediate representation (IR) or execute bytecode optimization passes. It walks the typed AST and writes WebAssembly opcodes directly into byte buffers.
2. `src/codegen/functions/frame.rs` allocates stack slots and patches the frame size. `src/codegen/functions/emit.rs` emits the stack overflow check, and `src/codegen/objects/cleanup.rs` handles scope and temporary destruction.
3. The prologue uses fixed-width, 5-byte LEB128 placeholders for the frame size and alignment mask. Codegen patches them after lowering the function body.
4. **Binary Section Assembly**: Packs types, imports, functions, tables, memory, globals, exports, elements, code bodies, and data segments into the standard WebAssembly binary module format (`src/wasm/module.rs`).
5. **List initialization and array allocation.** Lowering emits zero-fill stores for empty braces and initializes aggregate fields, bases, and omitted array elements. When an allocating array needs a count cookie, the header size preserves element alignment. Standard placement array new returns the supplied address and keeps the count in the current frame. A construction guard tracks only completed elements and destroys them in reverse order on exception. Deallocation follows the [allocation rules](../user/supported-cpp.md#allocation-behavior).
6. **Bulk Memory Operations**: Lowers struct byte copies to `memory.copy` (`0xFC 0x0A`) and scalar array zero-initialization to `memory.fill` (`0xFC 0x0B`), eliminating repetitive unrolled load/store instructions and closure monomorphization. Emitted binaries require host WebAssembly runtime support for the bulk memory operations proposal (standard in modern browsers and Node.js >= 12).
7. **Native Exception Unwinding and Typed Catch Matching**: Wraps throwing and calling functions in a WebAssembly `try_table (catch_all_ref $unwind)` block. Emits liveness mask operations over the first i64 local and any additional frame words to track object construction, destroying active locals, parameters, and temporaries in reverse construction order during unwinding (`src/codegen/exceptions/unwind.rs`). Encloses constructor initializers in function-try-block handlers to unwind completed subobjects if an initializer throws (`src/codegen/functions/emit.rs`, `src/codegen/exceptions/try_block.rs`). Allocates heap exception objects with metadata headers (type ID, destructor vtable index, flags, size), carrying the pointer over WebAssembly tag 0. Emits dynamic catch dispatch blocks evaluating `__cppbolt_can_catch` for exact matches, collision-free bitfield-encoded pointer type IDs, ISO C++17 multi-level pointer qualification conversions, void and nullptr pointer matches, and derived-to-base subobject offsets (`src/codegen/exceptions/matching.rs`). Binds catch parameters by reference (with in-place mutation) or by value (copy constructor or byte copy), invokes exception object destructors on normal, return, break, or continue exits, and propagates unmatched exceptions to outer try blocks (`src/codegen/exceptions/try_block.rs`, `src/codegen/exceptions/catch_parameter.rs`, `src/codegen/exceptions/throw.rs`). Guards conditional temporary cleanups on both normal and unwinding exit paths (`src/codegen/objects/cleanup.rs`). Generated catch-all handlers check for the private process-exit tags before dispatching to C++ handlers or running cleanup. See [explicit process exit](runtime.md#4-explicit-process-exit).
8. **Virtual bases and vbptrs**: For every class with virtual bases, `emit_vbptr_blocks` emits one offset table per subobject that carries a vbptr; entries are the signed delta from that subobject to each transitive virtual base in the complete object. Constructors, global initializers and aggregate fills install vbptrs before base constructors run, while base-object constructor variants leave the most-derived object's vbptrs untouched. Member access, virtual dispatch, and member-pointer applications that cross a virtual base load the offset through the vbptr at runtime (`src/codegen/expressions/lvalue.rs`, `src/codegen/calls/member.rs`, `src/codegen/member_pointers/receiver.rs`). Secondary vtable cells shadowed by a shared virtual base are emitted uninstalled and resolved through a PMF registry block keyed by primary vtable and declaring class.
9. **RTTI side tables**: When `Sema::uses_rtti` is set, codegen emits one `type_info`-shaped record per polymorphic class: `(name pointer, type id, base count, (base id, complete-object offset) pairs)`. A directory indexed by type id holds record addresses, and a side table maps each emitted vtable address to its class type id. Emitted `__cppbolt_dynamic_cast` and `__cppbolt_typeid_of` helpers identify the dynamic type through the loaded vptr, compute `complete = source - source_offset` then `complete + target_offset` using the dynamic record, and support pointer, reference, cross-cast and virtual-base casts (ADR 0017). `std::bad_cast` and `std::bad_typeid` payloads get synthesized `what()` vtables when `<typeinfo>` or `<new>` is not included.
10. **Builtin lowering**: `__builtin_ctzg` lowers to Wasm `i32.ctz`/`i64.ctz` with a zero fallback, and `__builtin_mul_overflow` widens or decomposes the operands, writes the product through the result pointer, and returns whether the result is out of range. Both use reusable frame slots and guard against nested calls (`src/codegen/calls/emit.rs`).
11. **Function reachability**. Codegen follows call aliases from the entry point and other roots before emitting bodies. Operator aliases match complete names, so a comparison does not retain shift or stream operators. Taking a non-static method address adds the resolved member pointer to the function table.

---

## 2. Key Data Structures

- `Codegen<'a>`: The top-level code generator state:
  - `sema: &'a Sema`: Reference to verified semantic layouts and symbols.
  - `module: WasmModule`: The in-memory WebAssembly module.
  - `string_table: HashMap<String, u32>`: Interned string literal offsets.
  - `next_data_offset: u32`: Allocation pointer for static data starting at `DATA_BASE`.
  - `func_indices: HashMap<String, u32>`: Function indices for direct calls.
  - `vtable_offsets: HashMap<String, Vec<(u32, u32)>>`: Pairs of object vptr offsets and vtable addresses for each class.
- `FunctionContext` holds per-function lowering state in `src/codegen/functions/context.rs`.
  - `fp_local: u32`: Local variable holding the frame pointer.
  - `scratch1..2, scratch_i64, scratch_f64`: Reserved Wasm locals for temporary operand staging.
  - `var_offsets: HashMap<String, u32>`: Byte offsets from the frame pointer for each local variable.
  - `frame_size: i32`: Computed total frame size.
  - `frame_size_patches: Vec<usize>`: Byte offsets in the code buffer requiring 5-byte LEB128 frame size patching.
  - `cleanup_mask_local: u32`: Index of the first i64 liveness word. Additional words use zero-initialized frame slots tracked in `cleanup_mask_extra_offsets`.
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
    - Subtract frame_size and align the result down to get fp
    - Save the incoming stack pointer at fp and set global 0 to fp
    - Trap if fp is below LOCAL_FRAME_GUARD (64 KiB)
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
    - Restore the saved incoming stack pointer
    - Return value
```

### By-value class parameters

Every by-value class parameter is caller-owned. Call lowering materializes the
argument as a caller temporary - through the copy/move constructor, or a byte
copy for trivially copyable types without one - in
`src/codegen/calls/arguments.rs`. The callee binds the parameter to the passed
address with `bind_indirect_param` in `src/codegen/functions/emit.rs`, so
mutations affect the object the caller owns and destroys at the end of the
full-expression. This follows [expr.call]/4, which places parameter
initialization and destruction in the calling function's context, so a
throwing destructor reaches the caller's unwind handler. Direct and indirect
calls, constructors, placement allocation, and unwind cleanup agree on that
convention.

### Variadic calls

A variadic function takes a hidden trailing `i32` parameter: the address of
the caller's varargs block. The caller applies the default argument promotions and stores the extra
arguments in its frame. Each slot is 8-byte aligned and its size rounds up to
a multiple of 8, with a minimum of 8 bytes. The caller passes the block address
after the fixed arguments (`src/codegen/calls/arguments.rs`). The callee stores it in
`va_base_slot` (`src/codegen/functions/emit.rs`); `__builtin_va_start` returns
it, and the embedded `<stdarg.h>` implements `va_arg` as a strided pointer bump
over `va_list = unsigned char*`. The block lives in the caller frame, so it
needs no unwind bookkeeping. Function-pointer types carrying `...` append the
same hidden parameter to their `call_indirect` type.

### Construction and unwind cleanup

Codegen registers a free-only cleanup while it constructs a heap temporary or
an aggregate return buffer. Registered subobject destructors run first if an
initializer throws. Once construction succeeds, the caller takes ownership of
the completed result or the full-expression temporary list takes over. For a
partially built local aggregate, exception cleanup destroys only the
subobjects whose initialization completed.
See `src/codegen/objects/cleanup.rs` and
`tests/exceptions/temporaries/heap_temp.rs`.

### The 5-Byte LEB128 Placeholder Technique
The prologue emits a fixed 5-byte LEB128 placeholder because the final frame size depends on the locals and temporaries allocated while lowering the body.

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
the class-valued operands (`src/codegen/expressions/overloaded_binary.rs`,
`src/codegen/calls/lookup.rs`).

Type queries share this lookup. A hidden friend is registered only under its
mangled name and its enclosing class, so a source-name lookup alone finds the
runtime builtin fallback and reports a scalar result. That wrong result type
corrupts initialization and the call ABI for class-valued returns.

The operand expressions travel with the lookup. Reference binding ranks a
prvalue against an rvalue-reference parameter and an lvalue against a mutable
reference; ranking from types alone treats every operand as an lvalue and
selects the wrong overload. Type queries and call emission use the same
operands so both agree on the selected function.
