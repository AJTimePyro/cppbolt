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
| `dealloc_buffer` | `(ptr: i32, size: i32) -> void` | Frees an allocated input buffer if compilation is aborted before calling `compile_wasm`. |
| `compile_wasm` | `(ptr: i32, len: i32) -> i32` | Compiles UTF-8 source text. Returns a pointer to the emitted `.wasm` binary on success, or `0` on error. |
| `get_result_len` | `() -> i32` | Returns the byte length of the successful compilation result. |
| `free_result` | `(ptr: i32, len: i32) -> void` | Releases the compiled result buffer back to the compiler allocator. |
| `get_error_ptr` | `() -> i32` | Returns a pointer to the static null-terminated error string if compilation failed. |
| `get_error_len` | `() -> i32` | Returns the byte length of the static error string. |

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
const resultPtr = wasm.compile_wasm(inputPtr, encoded.length);

if (resultPtr === 0) {
    // Compilation failed: read static error message
    const errLen = wasm.get_error_len();
    const errPtr = wasm.get_error_ptr();
    const errBytes = new Uint8Array(wasm.memory.buffer, errPtr, errLen);
    const message = new TextDecoder().decode(errBytes);
    console.error("Compilation error:\n" + message);
} else {
    // Compilation succeeded: copy out emitted WebAssembly bytecode
    const resultLen = wasm.get_result_len();
    const outputBytes = new Uint8Array(wasm.memory.buffer, resultPtr, resultLen).slice();
    
    // Explicitly release the result buffer
    wasm.free_result(resultPtr, resultLen);

    // outputBytes is now a complete, standalone .wasm binary ready to run!
}
```

The error buffer is private static storage owned by the compiler; failed compilations never leak linear memory. Bounded memory consumption across repeated compilations is verified by `tests/node/ffi_lifecycle.js`.

---

## 2. Program Execution Host Runtime (`web/host.js`)

When a compiled C++ program runs, its WebAssembly module expects an imported `env` namespace providing standard character and numeric I/O. `tools/build_web_host.sh` bundles `npm/src/host.ts` as `web/host.js` for the browser and as `web/host.cjs` for Node.js. `tools/build_site.sh` runs that step automatically.

```javascript
// web/host.js exposes createWasmHost (and WasmExit) as a browser global
// (CppBoltHost).
const { createWasmHost, WasmExit } = CppBoltHost;
const host = createWasmHost({
    stdin: "",                              // string, or () => number for streaming input
    onStdout: (text) => console.log(text),  // streaming output hook
    onExit: (code) => console.log("exit", code),
});

// host.imports provides the imports needed by the compiled C++ program
const program = await WebAssembly.instantiate(outputBytes, host.imports);

let exitCode = 0;
try {
    exitCode = program.instance.exports.main() ?? 0;
} catch (error) {
    // Calling exit(code) always stops the program by throwing WasmExit.
    // Direct users should rethrow anything else, which is a genuine trap.
    if (!(error instanceof WasmExit)) {
        throw error;
    }
    exitCode = error.code;
}

// Everything the program wrote before it exited
console.log(host.getStdout(), "exit", exitCode);
```

`exit(code)` invokes `onExit` (when supplied) and then throws a `WasmExit`
whose `code` property is the requested status. The throw is what stops the
WebAssembly program; it never terminates the embedding JavaScript host. Prefer
`CppBoltRunner` or `AsyncCppBoltRunner` (see the npm package README) to get the exit code
in `RunResult` without catching `WasmExit`, or to enforce execution timeouts and cancellation.

### Imported Environment Functions

| Import | Signature | Behavior |
|---|---|---|
| `env.print_char` | `(ch: i32) -> void` | Writes the low byte to stdout. |
| `env.print_int` | `(val: i64, radix: i32, width: i32, prec: i32, flags: i32) -> i32` | Formats an integer to stdout. Radix zero writes the low byte to stderr and ignores width, precision and flags. Returns the number of bytes written. |
| `env.print_double` | `(val: f64, width: i32, prec: i32, mode: i32, flags: i32) -> i32` | Formats double in general (`0`), fixed (`1`), scientific (`2`), or hexadecimal (`3`) mode. Returns the number of bytes written. |
| `env.read_char` | `() -> i32` | Reads next character byte from stdin buffer (returns `-1` on EOF). |
| `env.exit` | `(code: i32) -> void` | Stops execution with the given status code by throwing `WasmExit`. |

For guest `std::exit`, the compiler runs static destruction before calling `env.exit`. The synchronous and worker runners report the guest exit code and retain output produced during cleanup.

The runners return `stdout` and `stderr` separately. Set `onStdout` and `onStderr` in the host options for synchronous runs or in the run options for worker runs.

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
        │<── host.print_char / print_int (stdout) ────────────────────────────│
        │                                                                     │
```

`AsyncCppBoltRunner` and `compileAndRunAsync` run compiled programs in a background worker (`worker_threads` in Node.js, or an embedded Web Worker in browsers).

### Isolated Worker Execution (`AsyncCppBoltRunner`)

For user-submitted code or long-running computations, cppbolt provides worker-isolated execution through `AsyncCppBoltRunner` and `compileAndRunAsync`. In Node.js, these use `node:worker_threads`; in browsers, they use a Web Worker created from an embedded blob bundle.

The runner accepts `RunOptions`:
- `timeoutMs`: Terminates the worker after the given duration and throws a `TimeoutError` containing any stdout produced before termination.
- `signal`: An `AbortSignal` allowing manual cancellation.
- `stdin`: String input forwarded to `env.read_char`.
- `onStdout`: Callback invoked as stdout chunks stream in.

The runner cleanly distinguishes instantiation errors, execution traps, and normal completion:
- Malformed or incompatible WebAssembly bytecode rejects the returned promise with the underlying `CompileError` or `LinkError`.
- WebAssembly traps (`WebAssembly.RuntimeError` or stack overflow `RangeError`) resolve with exit status `134` (`SIGABRT`), matching the behavior of the synchronous runner.
- The constructor `new AsyncCppBoltRunner()` accepts an optional host; omitting it uses the default runtime host within the worker.
- Abnormal worker exits (such as unhandled terminations) reject the run promise with the exit code.
- Browser environments can import `dist/index.browser.mjs` directly or use the `"cppbolt/browser"` package export.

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
