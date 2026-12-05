const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { AsyncCppBoltRunner, CppBoltRunner, createWasmHost } = require("../../npm/dist/index.js");
const { loadCompilerFromBytes } = require("../../npm/dist/compiler.js");

async function testStreams() {
    const compilerPath = path.resolve(__dirname, "../../target/wasm32-unknown-unknown/release/cppbolt.wasm");
    const compiler = await loadCompilerFromBytes(fs.readFileSync(compilerPath));
    const bytes = compiler.compile(`
#include <cstdio>
#include <iostream>
int main() {
    int peeked = std::cin.peek();
    int first = std::getchar();
    int second = std::cin.get();
    int eof = std::cin.peek();
    std::cout << "bytes ";
    std::printf("%d %d %d %d", peeked, first, second, eof);
    std::cout << " end";
}`);
    const input = [0, 255, -1];
    const chunks = [];
    const host = createWasmHost({ stdin: () => input.shift(), onStdout: chunk => chunks.push(chunk) });
    const result = await new CppBoltRunner(host).run(bytes);
    assert.equal(result.exitCode, 0);
    assert.equal(result.stdout, "bytes 0 0 255 -1 end");
    assert.equal(chunks.join(""), result.stdout);
    assert.deepEqual(input, []);

    const binaryOutput = compiler.compile(`
#include <iostream>
#include <string>
int main() {
    std::string text("A");
    text.push_back(0);
    text.push_back('B');
    std::cout << text;
}`);
    const binaryResult = await new CppBoltRunner(createWasmHost({})).run(binaryOutput);
    assert.equal(binaryResult.exitCode, 0);
    assert.equal(binaryResult.stdout, "A\0B");

    const limits = compiler.compile(`
#include <iostream>
int main() {
    double value;
    std::cin >> value;
    std::cout << (value == 1.7976931348623157e308) << ' ' << std::cin.fail();
}`);
    for (const [stdin, expected] of [["1.7976931348623157e308", "1 0"], ["1e500", "1 1"]]) {
        const result = await new CppBoltRunner(createWasmHost({ stdin })).run(limits);
        assert.equal(result.exitCode, 0);
        assert.equal(result.stdout, expected);
    }

    const lifetime = compiler.compile(`
#include <cstdlib>
#include <iostream>
struct Life {
    Life() { std::cout << 'I'; }
    ~Life() { std::cerr << 'D'; }
};
Life life;
int main() {
    std::cout << 'M';
    std::exit(7);
}`);
    const worker = new AsyncCppBoltRunner();
    for (let run = 0; run < 2; ++run) {
        const exits = [];
        const sync = new CppBoltRunner(createWasmHost({ onExit: code => exits.push(code) }));
        const result = await sync.run(lifetime);
        assert.equal(result.stdout, "IMD");
        assert.equal(result.exitCode, 7);
        assert.deepEqual(exits, [7]);
        const isolated = await worker.run(lifetime);
        assert.equal(isolated.stdout, "IMD");
        assert.equal(isolated.exitCode, 7);
    }
}

testStreams().catch(error => { console.error(error); process.exitCode = 1; });
