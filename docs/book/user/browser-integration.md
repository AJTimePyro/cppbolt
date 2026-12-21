# Browser Integration & Host Interface

`cppbolt` is designed to run both natively and inside modern WebAssembly environments (browsers and Node.js). To achieve complete independence from external runtimes like Emscripten, `cppbolt` defines two clear interfaces:

1. **Compiler C ABI**: Exported functions that allow JavaScript host code to pass C++ source strings into the compiler WebAssembly instance and retrieve compiled WebAssembly binaries or error messages.
2. **Execution Host Interface (`npm/src/host.ts`)**: Import functions required by compiled WebAssembly programs to perform console I/O, format numbers, and exit. The browser and Node bundles are generated from this TypeScript source.

---

## 1. Compiler WebAssembly C ABI

When built with `--target wasm32-unknown-unknown --lib`, `cppbolt` exports a low-level C ABI implemented in `src/ffi.rs`. Memory management is explicit: each compilation result is an independent boxed slice that must be allocated and released through matching functions.

### Exported Functions

| Export | Signature | Description |
|---|---|---|
| `alloc_buffer` | `(size: i32) -> i32` | Allocates an uninitialized input buffer of `size` bytes in the compiler's linear memory. |
| `dealloc_buffer` | `(ptr: i32, size: i32) -> void` | Releases the input buffer. Pass the original allocation size. |
| `compile_wasm` | `(ptr: i32, len: i32) -> i32` | Borrows and compiles UTF-8 source text. Returns a pointer to the emitted `.wasm` binary on success, or `0` on error. |
| `get_result_len` | `() -> i32` | Returns the byte length of the successful compilation result. |
| `free_result` | `(ptr: i32, len: i32) -> void` | Releases the compiled result buffer back to the compiler allocator. |
| `get_error_ptr` | `() -> i32` | Returns a pointer to the compiler's static diagnostic buffer. |
| `get_error_len` | `() -> i32` | Returns the byte length of the diagnostic. |

### JavaScript Embedding Example

```javascript
// Step 1: Instantiate the compiler WebAssembly module
const compilerBytes = await fetch("pkg/cppbolt_bg.wasm").then(r => r.arrayBuffer());
const { instance } = await WebAssembly.instantiate(compilerBytes, {});
const wasm = instance.exports;

// Step 2: Encode source text and copy into compiler memory
const sourceText = 'int main() { return 42; }';
const encoded = new TextEncoder().encode(sourceText);
const inputPtr = wasm.alloc_buffer(encoded.length);
new Uint8Array(wasm.memory.buffer, inputPtr, encoded.length).set(encoded);

// Step 3: Run compilation
let resultPtr;
try {
    resultPtr = wasm.compile_wasm(inputPtr, encoded.length);
} finally {
    wasm.dealloc_buffer(inputPtr, encoded.length);
}

if (resultPtr === 0) {
    const errLen = wasm.get_error_len();
    const errPtr = wasm.get_error_ptr();
    const errBytes = new Uint8Array(wasm.memory.buffer, errPtr, errLen);
    throw new Error(new TextDecoder().decode(errBytes));
}

const resultLen = wasm.get_result_len();
const outputBytes = new Uint8Array(wasm.memory.buffer, resultPtr, resultLen).slice();
wasm.free_result(resultPtr, resultLen);
```

The host owns the input allocation and releases it with `dealloc_buffer`, whether
compilation succeeds, fails, or is skipped. Copy the successful result before
calling `free_result`. A diagnostic lives in compiler-owned storage until the next
compilation. Recreate typed-array views after calls that can grow linear memory.
`tests/node/ffi_lifecycle.js` checks repeated compilation and buffer release.

---

## 2. Program Execution Host Runtime (`web/host.js`)

When a compiled C++ program runs, its WebAssembly module expects an imported `env` namespace providing standard character and numeric I/O. `tools/build_web_host.sh` bundles `npm/src/host.ts` as `web/host.js` for the browser and as `web/host.cjs` for Node.js. `tools/build_site.sh` runs that step automatically.

Load the generated `host.js` with a classic script tag to make `CppBoltHost` available, then run the `outputBytes` from the compilation example.

```javascript
const { createWasmHost, isWasmExit } = CppBoltHost;
const host = createWasmHost({
    stdin: "",
    onStdout: (text) => console.log(text),
    onStderr: (text) => console.error(text),
});

const program = await WebAssembly.instantiate(outputBytes, host.imports);
const { main, _start } = program.instance.exports;
const entry = main ?? _start;

let exitCode = 0;
try {
    exitCode = entry?.() ?? 0;
} catch (error) {
    if (!isWasmExit(error)) throw error;
    exitCode = error.code;
}

const result = { stdout: host.getStdout(), stderr: host.getStderr(), exitCode };
```

The host's `env.exit(code)` calls `onExit` if supplied. It throws `WasmExit` after the callback returns, or immediately if there is no callback. `CppBoltRunner` and `AsyncCppBoltRunner` handle that signal and return the status in `RunResult`.

### Imported Environment Functions

| Import | Signature | Behavior |
|---|---|---|
| `env.print_char` | `(ch: i32) -> void` | Writes the low byte to stdout. |
| `env.print_int` | `(val: i64, radix: i32, width: i32, prec: i32, flags: i32) -> i32` | Formats an integer to stdout. Radix zero writes the low byte to stderr and ignores width, precision and flags. Returns the number of bytes written. |
| `env.print_double` | `(val: f64, width: i32, prec: i32, mode: i32, flags: i32) -> i32` | Formats a double in general (`0`), fixed (`1`), scientific (`2`), or hexadecimal (`3`) mode. Writes to stdout by default. Bit 7 selects stderr. Returns the number of bytes written. |
| `env.read_char` | `() -> i32` | Reads the next stdin byte from the UTF-8 string or byte callback. Returns `-1` on EOF. |
| `env.exit` | `(code: i32) -> void` | Stops execution with the given status. A custom host must leave the guest without returning to it. |

Guest `std::exit` runs static destruction before calling `env.exit`. The default `abort()` and `std::terminate()` paths skip static destruction and report status 134. Both runners retain output written before the program stopped, including output from static destructors.

See [explicit process exit](../internals/runtime.md#4-explicit-process-exit) for cases where an abrupt path can notify the host twice.

The runners return `stdout` and `stderr` separately. Set `onStdout` and `onStderr` in the host options for synchronous runs or in the run options for worker runs. A negative precision argument to `print_double` selects the default precision of 6. Hexadecimal mode ignores precision.

#### Formatting Flags Bitmask
For `print_int` and `print_double`:
- **Bit 0 (`0x01`)**: Zero-padding (`'0'`).
- **Bit 1 (`0x02`)**: Left-alignment (`'-'`).
- **Bit 2 (`0x04`)**: Always show sign (`'+'`).
- **Bit 3 (`0x08`)**: Space sign (`' '`).
- **Bit 4 (`0x10`)**: Uppercase hex/exponent (`'X'`, `'E'`).
- **Bit 5 (`0x20`)**: Unsigned integer conversion (`print_int` only).
- **Bit 6 (`0x40`)**: Alternate format (`'#'`).
- **Bit 7 (`0x80`)**: Write to stderr (`print_double` only).
- **Bit 8 (`0x100`)**: Pad after the sign or a leading hexadecimal prefix for internal alignment (`print_double` only).
- **Bits 16–24**: Fill byte plus one, with zero selecting a space (`print_double` only).

---

## 3. Web Worker Architecture in the Playground

Compiling complex C++ programs with deep recursion can consume significant CPU cycles. To ensure smooth browser UI responsiveness, the browser playground (`web/playground.html`) offloads all compiler work to a Web Worker (`web/playground-worker.ts`):

```text
 Playground Page (UI)              Web Worker (Compiler)           Compiled C++ Instance
        │                                  │                                  │
        │── postMessage({compile, code}) ─>│                                  │
        │                                  │── compile_wasm(ptr, len)         │
        │                                  │                                  │
        │<─ postMessage({success, bytes}) ─│                                  │
        │                                                                     │
        │── WebAssembly.instantiate(wasmBytes, hostEnv) ─────────────────────>│
        │── exports.main() ──────────────────────────────────────────────────>│
        │                                                                     │
        │<── host output (stdout and stderr) ─────────────────────────────────│
        │                                                                     │
```

The playground collects both channels and appends a `[stderr]` section when the program writes to stderr.

### Isolated Worker Execution (`AsyncCppBoltRunner`)

`AsyncCppBoltRunner` and `compileAndRunAsync` run compiled programs in a worker. In Node.js they use `node:worker_threads`. In browsers they create a Web Worker from a Blob. Each run creates its own host, so pass I/O settings in the run options.

The runner accepts `RunOptions`:
- `timeoutMs` sets the execution limit. The promise rejects with `TimeoutError` when it expires.
- `signal` takes an `AbortSignal` for cancellation. The promise rejects with `AbortError` on abort. Both errors carry the `stdout` and `stderr` chunks already delivered by the worker, along with `elapsedMs`.
- `stdin` supplies a string that the worker encodes as UTF-8.
- `onStdout` and `onStderr` receive decoded output. The worker batches stdout by line and forwards pending stdout before forwarding stderr.

Both runners resolve execution traps with exit status `134`. For malformed or incompatible Wasm, the synchronous runner propagates the instantiation error. The worker rejects with an `Error` carrying the message. Browser environments can import `dist/index.browser.mjs` directly or use the `"cppbolt/browser"` package export.

### Shareable URLs
The playground supports URL query parameters so interactive code snippets can be shared:
- `code`: URL-encoded C++ source code.
- `run=1`: Automatically compiles and executes the program upon loading without requiring a button click.
- `compiler`: Custom URL path to a `cppbolt_bg.wasm` compiler binary.

Example:
```text
http://localhost:8000/?run=1&code=int%20main()%20%7B%20return%200%3B%20%7D
```

Execution flow in Node.js and headless browser flows is covered by `tests/browser_flow.rs`.
