import {
	AbortError,
	type RunOptions,
	type RunResult,
	TimeoutError,
} from "../runner.js";
import type { WorkerMessage } from "./worker-core.js";

export function runWorker(
	start: (
		onMessage: (message: WorkerMessage) => void,
		onError: (error: Error) => void,
	) => void,
	dispose: () => void,
	options?: RunOptions,
): Promise<RunResult> {
	const started = performance.now();
	let stdout = "";
	let stderr = "";

	return new Promise((resolve, reject) => {
		let settled = false;
		let timer: ReturnType<typeof setTimeout> | undefined;
		const { signal, timeoutMs, onStdout, onStderr } = options ?? {};

		function cleanup() {
			settled = true;
			clearTimeout(timer);
			signal?.removeEventListener("abort", abort);
			dispose();
		}
		function fail(error: unknown) {
			if (settled) return;
			cleanup();
			reject(error instanceof Error ? error : new Error(String(error)));
		}
		function abort() {
			fail(new AbortError(stdout, performance.now() - started, stderr));
		}
		function message(msg: WorkerMessage) {
			if (settled) return;
			switch (msg.type) {
				case "stdout":
				case "stderr":
					if (msg.type === "stdout") stdout += msg.chunk;
					else stderr += msg.chunk;
					try {
						const callback = msg.type === "stdout" ? onStdout : onStderr;
						callback?.(msg.chunk);
					} catch (error) {
						fail(error);
					}
					break;
				case "done":
					cleanup();
					resolve({
						stdout,
						stderr,
						exitCode: msg.exitCode,
						elapsedMs: msg.elapsedMs,
					});
					break;
				case "error":
					fail(new Error(msg.error));
			}
		}

		if (signal?.aborted) {
			fail(new AbortError(stdout, 0, stderr));
			return;
		}
		signal?.addEventListener("abort", abort);
		if (timeoutMs && timeoutMs > 0) {
			timer = setTimeout(() => {
				fail(
					new TimeoutError(
						`Execution timed out after ${timeoutMs}ms`,
						stdout,
						timeoutMs,
						stderr,
					),
				);
			}, timeoutMs);
		}
		try {
			start(message, fail);
		} catch (error) {
			fail(error);
		}
	});
}
