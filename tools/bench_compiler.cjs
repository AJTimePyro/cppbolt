const { createHash } = require("node:crypto");
const { readFileSync } = require("node:fs");
const { resolve } = require("node:path");
const { gzipSync } = require("node:zlib");

const fixtures = [
  ["c_basics/types/arithmetic", 50],
  ["stdlib/vector/vector_basic", 1],
  ["cxx17/library/queue/queue_basic", 1],
  ["stdlib/unordered_map/unordered_map_basic", 1],
];

function compile(exports, source) {
  const input = exports.alloc_buffer(source.length);
  try {
    new Uint8Array(exports.memory.buffer, input, source.length).set(source);
    const output = exports.compile_wasm(input, source.length);
    if (!output) {
      const message = Buffer.from(
        new Uint8Array(exports.memory.buffer, exports.get_error_ptr(), exports.get_error_len()),
      ).toString("utf8");
      throw new Error(message);
    }
    const length = exports.get_result_len();
    try {
      // Copy the bytes before returning the result buffer to the compiler.
      return Buffer.from(new Uint8Array(exports.memory.buffer, output, length));
    } finally {
      exports.free_result(output, length);
    }
  } finally {
    exports.dealloc_buffer(input, source.length);
  }
}

function measure(exports, source, count) {
  const start = performance.now();
  let output;
  for (let index = 0; index < count; index++) output = compile(exports, source);
  return { milliseconds: (performance.now() - start) / count, output };
}

function compareFixture(builds, fixture, count) {
  const source = readFileSync(resolve(__dirname, "..", "tests", fixture + ".cpp"));
  const runs = builds.map((build) => ({
    ...build,
    exports: new WebAssembly.Instance(build.module, {}).exports,
    times: [],
  }));
  const outputs = runs.map((run) => measure(run.exports, source, count).output);
  for (let round = 0; round < 3; round++) {
    const order = round % 2 === 0 ? runs : [...runs].reverse();
    for (const run of order) {
      const result = measure(run.exports, source, count);
      if (!outputs[0].equals(result.output)) {
        console.error(`Emitted wasm differs for ${fixture} using ${run.path}`);
        process.exitCode = 1;
      }
      run.times.push(result.milliseconds);
    }
  }
  for (const [index, run] of runs.entries()) {
    run.times.sort((left, right) => left - right);
    console.log(JSON.stringify({
      fixture,
      compiler: run.path,
      milliseconds: run.times[1],
      linearMemoryBytes: run.exports.memory.buffer.byteLength,
      outputBytes: outputs[index].length,
      outputSha256: createHash("sha256").update(outputs[index]).digest("hex"),
    }));
  }
}

const paths = process.argv.slice(2);
if (!paths.length || paths.length > 2) {
  console.error("Usage: node tools/bench_compiler.cjs <baseline.wasm> [candidate.wasm]");
  process.exit(2);
}
const builds = paths.map((path) => {
  const bytes = readFileSync(path);
  console.log(JSON.stringify({
    compiler: path,
    rawBytes: bytes.length,
    gzipBytes: gzipSync(bytes, { level: 9 }).length,
  }));
  return { path, module: new WebAssembly.Module(bytes) };
});
for (const [fixture, count] of fixtures) compareFixture(builds, fixture, count);
