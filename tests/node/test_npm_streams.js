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

    const byteIO = compiler.compile(`
#include <iomanip>
#include <iostream>
int main() {
    char bytes[3];
    std::cin.read(bytes, 3);
    std::cout << std::setw(3);
    std::cout.write(bytes, 0).write(bytes, std::cin.gcount()) << '!';
    std::cerr.write(bytes + 1, 2);
}`);
    const byteOptions = { stdin: "A\0B" };
    for (const runner of [new CppBoltRunner(createWasmHost(byteOptions)), new AsyncCppBoltRunner()]) {
        const result = await runner.run(byteIO, byteOptions);
        assert.equal(result.exitCode, 0);
        assert.equal(result.stdout, "A\0B  !");
        assert.equal(result.stderr, "\0B");
    }

    const replay = compiler.compile(`
#include <iostream>
int main() {
    char bytes[2];
    std::cout << std::cin.readsome(bytes, 2);
    std::cin.get();
    std::cin.peek();
    std::cin.unget();
    std::cout << std::cin.readsome(bytes, 0);
    std::cout << std::cin.readsome(bytes, 2) << std::cin.gcount();
    std::cout.write(bytes, 2);
    std::cin.putback('?');
    std::cout << std::cin.bad() << std::cin.gcount();
    std::cout << std::cin.sync();
    std::cin.clear();
    std::cin.unget();
    std::cin.unget();
    std::cout << std::cin.bad();
}`);
    const inputBytes = [65, 66];
    let reads = 0;
    const replayHost = createWasmHost({ stdin: () => inputBytes[reads++] ?? -1 });
    const replayResult = await new CppBoltRunner(replayHost).run(replay);
    assert.equal(replayResult.exitCode, 0);
    assert.equal(replayResult.stdout, "0022AB1001");
    assert.equal(reads, 2);

    const quotedBytes = compiler.compile(`
#include <iomanip>
#include <iostream>
#include <string>
int main() {
    std::string text;
    std::cin.ignore(1);
    std::cin >> std::quoted(text);
    std::cout << std::quoted(text) << ' ' << std::cin.gcount();
}`);
    const quotedHost = createWasmHost({ stdin: 'X"A\0B"' });
    const quotedResult = await new CppBoltRunner(quotedHost).run(quotedBytes);
    assert.equal(quotedResult.exitCode, 0);
    assert.equal(quotedResult.stdout, '"A\0B" 1');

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

    const emptyBuffer = compiler.compile(`
#include <iomanip>
#include <iostream>
int main() {
    char buffer[4] = {'x', 0, 0, 0};
    std::cin >> std::setw(4) >> buffer;
    std::cout << (int)buffer[0] << ' ' << std::cin.width() << ' ' << std::cin.fail();
}`);
    assert.equal((await new CppBoltRunner(createWasmHost({})).run(emptyBuffer)).stdout, "0 0 1");

    const channels = compiler.compile(`
#include <cstdio>
#include <iomanip>
#include <iostream>
int main() {
    std::cout.put((char)0xc3);
    std::clog << "log:";
    std::cerr.put((char)0xce);
    std::cout.put((char)0xa9);
    std::clog.put((char)0xbb);
    std::printf("[%c]%c", 321, 322);
    std::clog << ' ' << std::hex << 31;
    std::cerr << ' ' << 31 << ' ' << 12.5 << ' ' << std::hexfloat << std::setfill((char)0) << std::setw(10) << 1.25;
}`);
    const stdoutChunks = [];
    const stderrChunks = [];
    const options = {
        onStdout: (chunk) => stdoutChunks.push(chunk),
        onStderr: (chunk) => stderrChunks.push(chunk),
    };
    const asyncRunner = new AsyncCppBoltRunner();
    for (const runner of [new CppBoltRunner(createWasmHost(options)), asyncRunner]) {
        const result = await runner.run(channels, options);
        assert.equal(result.exitCode, 0);
        assert.equal(result.stdout, "é[A]B");
        assert.equal(result.stderr, "log:λ 1f 31 12.5 " + "\0".repeat(2) + "0x1.4p+0");
        assert.equal(stdoutChunks.join(""), result.stdout);
        assert.equal(stderrChunks.join(""), result.stderr);
        stdoutChunks.length = 0;
        stderrChunks.length = 0;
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
        assert.equal(result.stdout, "IM");
        assert.equal(result.stderr, "D");
        assert.equal(result.exitCode, 7);
        assert.deepEqual(exits, [7]);
        const isolated = await worker.run(lifetime);
        assert.equal(isolated.stdout, "IM");
        assert.equal(isolated.stderr, "D");
        assert.equal(isolated.exitCode, 7);
    }
}

testStreams().catch(error => { console.error(error); process.exitCode = 1; });
