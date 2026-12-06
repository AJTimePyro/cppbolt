const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { AsyncCppBoltRunner, CppBoltRunner, createWasmHost } = require("../../npm/dist/index.js");
const { loadCompilerFromBytes } = require("../../npm/dist/compiler.js");

const compilerPath = path.resolve(__dirname, "../../target/wasm32-unknown-unknown/release/cppbolt.wasm");

async function testExit() {
    const compiler = await loadCompilerFromBytes(fs.readFileSync(compilerPath));
    const worker = new AsyncCppBoltRunner();
    const prefix = `#include <cstdio>
#include <cstdlib>
struct Life {
    char c;
    Life(char ch) : c(ch) {}
    ~Life() { std::putchar(c); }
};
Life first('A');
Life second('B');`;
    for (const [body, stdout, exitCode, notifications, stderr = "", runs = 1] of [
        [`void nested() noexcept { Life local('L'); std::exit(7); }
int main() {
    try { nested(); } catch (...) { std::putchar('C'); }
    std::putchar('M');
}`, "BA", 7, [7]],
        [`struct StopsDuringInit {
    StopsDuringInit() { std::putchar('S'); ::exit(9); }
    ~StopsDuringInit() { std::putchar('X'); }
};
StopsDuringInit stop;
Life later('X');
int main() { std::putchar('M'); }`, "SBA", 9, [9]],
        ["int main() { exit(0); }", "BA", 0, [0]],
        ["int main() { void (*run)(int) = std::exit; run(3); }", "BA", 3, [3]],
        [`void nested(bool stop) { Life local('L'); if (stop) std::exit(6); throw 1; }
int main() {
    try { nested(false); } catch (...) { std::putchar('C'); }
}`, "LCBA", 0, []],
        [`int main() {
    Life local('L');
    try { abort(); } catch (...) { std::putchar('C'); }
    std::putchar('M');
}`, "", 134, [134]],
        ["#include <exception>\nint main() { std::terminate(); }", "", 134],
        ["int main() { int (*p)() = nullptr; return p(); }", "", 134, []],
        ["int main() { Life local('L'); return 5; }", "LBA", 5, []],
        ["int main() { Life local('L'); }", "LBA", 0, []],
        [`#include <initializer_list>
std::initializer_list<int> values = {101, 202, 303};
struct Reporter {
    ~Reporter() {
        for (int value : values) std::printf("%d ", value);
    }
};
Reporter reporter;
int main() { std::exit(7); }`, "101 202 303 BA", 7, [7]],
        [`struct Throwing { ~Throwing() noexcept(false) { throw 42; } };
Throwing object;
int main() { std::exit(7); }`, "", 134, [134]],
        [`#include <iostream>
struct StreamLife {
    StreamLife() { std::cout << 'I'; }
    ~StreamLife() { std::cerr << 'D'; }
};
StreamLife life;
int main() {
    std::cout << 'M';
    std::exit(7);
}`, "IMBA", 7, [7], "D", 2],
    ]) {
        const bytes = compiler.compile(prefix + "\n" + body);
        for (let run = 0; run < runs; ++run) {
            const exits = [];
            const sync = new CppBoltRunner(createWasmHost({ onExit: code => exits.push(code) }));
            for (const runner of [sync, worker]) {
                const result = await runner.run(bytes);
                assert.equal(result.exitCode, exitCode, body);
                assert.equal(result.stdout, stdout, body);
                assert.equal(result.stderr, stderr, body);
            }
            if (notifications !== undefined) assert.deepEqual(exits, notifications, body);
        }
    }
}

testExit().catch(error => { console.error(error); process.exitCode = 1; });
