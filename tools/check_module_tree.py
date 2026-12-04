#!/usr/bin/env python3
"""Check that Cargo builds every Rust source in src, including unit test modules."""

from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory


def main() -> int:
    root = Path(__file__).resolve().parents[1]
    with TemporaryDirectory(prefix="cppbolt-dep-info-") as target:
        # Use a fresh target directory so deleted modules cannot appear in stale dep-info.
        subprocess.run(
            ["cargo", "test", "--lib", "--bins", "--no-run", "--target-dir", target],
            cwd=root,
            check=True,
        )
        compiled = {
            line[:-1].replace(r"\ ", " ")
            for dep in (Path(target) / "debug" / "deps").glob("*.d")
            for line in dep.read_text().splitlines()
            if line.startswith("src/") and line.endswith(".rs:")
        }
    sources = {path.relative_to(root).as_posix() for path in (root / "src").rglob("*.rs")}
    for path in sorted(sources - compiled):
        print(f"Source file not reached by Cargo: {path}")
    return int(not sources.issubset(compiled))


if __name__ == "__main__":
    raise SystemExit(main())
