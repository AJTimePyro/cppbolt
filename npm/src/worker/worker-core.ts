import { createWasmHost } from "../host.js";
import { runWasmEntry } from "../runner.js";

export type WorkerMessage =
	| { type: "stdout" | "stderr"; chunk: string }
	| { type: "done"; exitCode: number; elapsedMs: number }
	| { type: "error"; error: string };

export async function executeProgramInWorker(
	wasmBytes: Uint8Array,
	stdin: string,
	postMessage: (msg: WorkerMessage) => void,
): Promise<void> {
	const started = performance.now();
	try {
		let pendingChunk = "";
		const flushChunk = (): void => {
			if (!pendingChunk) return;
			postMessage({ type: "stdout", chunk: pendingChunk });
			pendingChunk = "";
		};

		const host = createWasmHost({
			stdin,
			onStderr: (chunk) => {
				flushChunk();
				postMessage({ type: "stderr", chunk });
			},
			onStdout: (chunk) => {
				pendingChunk += chunk;
				const lastNl = pendingChunk.lastIndexOf("\n");
				if (lastNl !== -1) {
					const toSend = pendingChunk.slice(0, lastNl + 1);
					pendingChunk = pendingChunk.slice(lastNl + 1);
					postMessage({ type: "stdout", chunk: toSend });
				}
			},
		});

		const { instance } = await WebAssembly.instantiate(
			wasmBytes as BufferSource,
			host.imports,
		);

		const exitCode = runWasmEntry(instance);
		host.getStdout();
		host.getStderr();
		flushChunk();

		postMessage({
			type: "done",
			exitCode,
			elapsedMs: performance.now() - started,
		});
	} catch (err: unknown) {
		postMessage({
			type: "error",
			error: err instanceof Error ? err.message : String(err),
		});
	}
}
