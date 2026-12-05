import path from "node:path";
import { Worker } from "node:worker_threads";
import type { WasmHost } from "./host.js";
import type { RunOptions, RunResult } from "./runner.js";
import { runWorker } from "./worker/run-worker.js";

export class AsyncCppBoltRunner {
	/**
	 * Executes WebAssembly modules inside a dedicated Node.js `worker_threads` instance.
	 * Host I/O configuration (stdin, streaming stdout) is passed per invocation via `RunOptions`.
	 */
	constructor(readonly host?: WasmHost | null) {}

	async run(wasmBytes: Uint8Array, options?: RunOptions): Promise<RunResult> {
		const workerPath = path.join(__dirname, "worker.node.js");
		const worker = new Worker(workerPath);
		return runWorker(
			(onMessage, onError) => {
				worker.on("message", onMessage);
				worker.on("error", onError);
				worker.on("exit", (code) => {
					onError(
						new Error(`Worker stopped unexpectedly with exit code ${code}`),
					);
				});
				worker.postMessage({ wasmBytes, stdin: options?.stdin ?? "" });
			},
			() => {
				void worker.terminate();
			},
			options,
		);
	}
}
