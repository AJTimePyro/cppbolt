import { type CppBoltCompiler, loadCompilerFromResponse } from "../npm/src/compiler.js";

let compiler: CppBoltCompiler | undefined;
let compilerUrl: string | undefined;

self.onmessage = async (event: MessageEvent<{ source: string; url: string; id: number }>) => {
    const { source, url, id } = event.data;
    let loadMs: number | null = null;
    let started: number | undefined;
    try {
        if (!compiler || compilerUrl !== url) {
            const loading = performance.now();
            compiler = await loadCompilerFromResponse(await fetch(url));
            compilerUrl = url;
            loadMs = performance.now() - loading;
        }
        started = performance.now();
        const bytes = compiler.compile(source);
        const compileMs = performance.now() - started;
        self.postMessage({ id, ok: true, bytes: bytes.buffer, compileMs, loadMs }, [bytes.buffer]);
    } catch (error) {
        const compileMs = started === undefined ? 0 : performance.now() - started;
        const diagnostic = error instanceof Error ? error.message : String(error);
        self.postMessage({ id, ok: false, diagnostic, compileMs, loadMs });
    }
};
