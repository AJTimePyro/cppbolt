import subprocess, sys
from pathlib import Path

def invoke(command, log):
    result = subprocess.run(["timeout", "-k", "2", "10", *command], capture_output=True, text=True)
    log.write_text(result.stdout + result.stderr)
    return result

name, exe = sys.argv[1:3]
out = Path("results") / name
out.mkdir(parents=True, exist_ok=True)
for p in sorted(Path("probes").glob("*.cpp")):
    result = []
    compilers = {"cppbolt": exe}
    if len(sys.argv) > 3:
        compilers |= {"gcc": "g++", "clang": "clang++"}
    for compiler, program in compilers.items():
        target = out / f"{p.stem}.{compiler}" 
        flags, run = ([], ["node", "run.cjs"]) if compiler == "cppbolt" else (["-std=c++17", "-O0"], [])
        r = invoke([program, *flags, str(p), "-o", str(target)], target.with_suffix(f".{compiler}.compile.log"))
        if r.returncode:
            first = next((line for line in r.stderr.splitlines() if 'error:' in line.lower() or 'static assertion' in line.lower()), r.stderr.splitlines()[0] if r.stderr else "")
            result.append(f"{compiler}=C{r.returncode} {first}")
        else:
            r = invoke([*run, str(target)], target.with_suffix(f".{compiler}.run.log"))
            result.append(f"{compiler}=R{r.returncode}")
    print(f"{p.stem:22}", " | ".join(result), flush=True)
