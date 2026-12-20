const fs = require("fs");
const {createWasmHost, isWasmExit} = require("/home/aj/projects/rea/cpp_web/web/host.cjs");
const host = createWasmHost({onExit(code) {
    process.stdout.write(host.getStdout());
    process.exit(code);
}});
WebAssembly.instantiate(fs.readFileSync(process.argv[2]), host.imports).then(({instance}) => {
    const status = instance.exports.main();
    process.stdout.write(host.getStdout());
    process.exitCode = status || 0;
}).catch(e => {
    if (!isWasmExit(e)) console.error(e);
    process.exitCode = 134;
});
