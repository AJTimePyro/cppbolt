import { isWasmExit, type WasmHost } from "./host.js";

/**
 * The outcome of running a compiled WebAssembly program.
 */
export interface RunResult {
	/** Everything the program wrote to stdout. */
	stdout: string;
	/** Everything the program wrote to stderr. */
	stderr: string;
	/** The program's exit status, or 134 if it trapped. */
	exitCode: number;
	/** Execution time in milliseconds if measured. */
	elapsedMs?: number;
}

/** Execution parameters for running compiled WebAssembly modules. */
export interface RunOptions {
	/** Optional execution timeout in milliseconds. Supported only by `AsyncCppBoltRunner`. */
	timeoutMs?: number;
	/** Optional AbortSignal to cancel execution prematurely. Supported only by `AsyncCppBoltRunner`. */
	signal?: AbortSignal;
	/** Optional stdin string forwarded to the program. */
	stdin?: string;
	/** Optional callback invoked with each chunk written to stdout. */
	onStdout?: (chunk: string) => void;
	/** Optional callback invoked with each chunk written to stderr. */
	onStderr?: (chunk: string) => void;
}

/** Error raised when execution exceeds `timeoutMs`. */
export class TimeoutError extends Error {
	readonly stdout: string;
	readonly stderr: string;
	readonly elapsedMs: number;

	constructor(message: string, stdout = "", elapsedMs = 0, stderr = "") {
		super(message);
		this.name = "TimeoutError";
		this.stdout = stdout;
		this.stderr = stderr;
		this.elapsedMs = elapsedMs;
	}
}

/** Error raised when execution is cancelled through an `AbortSignal`. */
export class AbortError extends TimeoutError {
	constructor(stdout = "", elapsedMs = 0, stderr = "") {
		super("Execution aborted", stdout, elapsedMs, stderr);
		this.name = "AbortError";
	}
}

export function runWasmEntry(instance: WebAssembly.Instance): number {
	const { main, _start } = instance.exports as {
		main?: () => number;
		_start?: () => number;
	};
	const entry = main ?? _start;
	try {
		return entry?.() ?? 0;
	} catch (error) {
		if (isWasmExit(error)) return error.code;
		// V8 reports Wasm stack overflow as RangeError.
		if (
			error instanceof WebAssembly.RuntimeError ||
			(error instanceof RangeError && /call stack/i.test(error.message))
		) {
			return 134;
		}
		throw error;
	}
}

/**
 * Instantiates and executes a compiled cppbolt module against a host.
 *
 * The runner knows nothing about how the bytes were produced, so it works
 * equally with bytes from `CppBoltCompiler.compile()` and with a `.wasm` file
 * loaded from disk or fetched from a URL.
 */
export class CppBoltRunner {
	constructor(private readonly host: WasmHost) {}

	/**
	 * Instantiates `wasmBytes`, calls the program entry point (`main`, falling
	 * back to `_start`), and collects stdout, stderr, and the exit status.
	 *
	 * A WebAssembly trap is reported as exit status 134 rather than thrown, so
	 * callers can inspect partial output the same way a shell would.
	 *
	 * Note: Synchronous `CppBoltRunner` executes on the current thread and does not
	 * support watchdog `timeoutMs` or cancellation via `signal`. For watchdog timeouts
	 * and cancellation, use `AsyncCppBoltRunner` or `compileAndRunAsync`.
	 */
	async run(wasmBytes: Uint8Array, _options?: RunOptions): Promise<RunResult> {
		const started = performance.now();
		const { instance } = await WebAssembly.instantiate(
			wasmBytes as BufferSource,
			this.host.imports,
		);

		const exitCode = runWasmEntry(instance);
		return {
			stdout: this.host.getStdout(),
			stderr: this.host.getStderr?.() ?? "",
			exitCode,
			elapsedMs: performance.now() - started,
		};
	}
}
