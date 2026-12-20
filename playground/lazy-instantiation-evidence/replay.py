from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import os
import re
import subprocess

out = Path("corpus-replay").resolve()
out.mkdir(exist_ok=True)
names = re.findall(r"^  \[FAIL\] (\S+) ", Path("prototype-cxx17.log").read_text(), re.M)
exe = Path("prototype-v1").resolve()
env = dict(os.environ, CPPBOLT_PROTOTYPE_LAZY="1", CPPBOLT_PROTOTYPE_ALIASES="1",
           TMPDIR=str(Path("tmp").resolve()))

def replay(name):
    log = out / f"{name}.log"
    log.parent.mkdir(exist_ok=True, parents=True)
    wasm = out / f"{name}.wasm"
    with log.open("w") as output:
        result = subprocess.run(["timeout", "-k", "2", "20", exe, f"tests/cxx17/{name}.cpp", "-o", wasm],
                                cwd="tree", stderr=output, stdout=output, env=env)
    return name, result.returncode

with ThreadPoolExecutor(max_workers=4) as workers:
    for name, status in workers.map(replay, names):
        print(f"{status}\t{name}", flush=True)
