import type { WasmHost } from "./host.js";
import type { RunOptions, RunResult } from "./runner.js";
import { runWorker } from "./worker/run-worker.js";

export class AsyncCppBoltRunner {
	/**
	 * Executes WebAssembly modules inside an isolated Web Worker instantiated from an embedded blob.
	 * Host I/O configuration (stdin, streaming stdout) is passed per invocation via `RunOptions`.
	 */
	constructor(readonly host?: WasmHost | null) {}

	async run(wasmBytes: Uint8Array, options?: RunOptions): Promise<RunResult> {
		if (typeof Worker === "undefined") {
			throw new Error(
				"AsyncCppBoltRunner requires Web Worker support in this environment",
			);
		}

		const blob = new Blob([__WORKER_BUNDLE__], {
			type: "application/javascript",
		});
		const workerUrl = URL.createObjectURL(blob);
		let worker: Worker;
		try {
			worker = new Worker(workerUrl);
		} catch (err) {
			URL.revokeObjectURL(workerUrl);
			throw new Error(
				`Failed to construct Web Worker. If Content Security Policy (CSP) is active, ensure 'worker-src blob:' (or 'script-src blob:') is allowed: ${(err as Error).message}`,
			);
		}

		return runWorker(
			(onMessage, onError) => {
				worker.onmessage = (event) => onMessage(event.data);
				worker.onerror = (event) => {
					event.preventDefault();
					onError(
						new Error(
							event.message ||
								"Web Worker execution failed. If using Content Security Policy, verify 'worker-src blob:' is allowed.",
						),
					);
				};
				worker.postMessage({ wasmBytes, stdin: options?.stdin ?? "" });
			},
			() => {
				worker.terminate();
				URL.revokeObjectURL(workerUrl);
			},
			options,
		);
	}
}
