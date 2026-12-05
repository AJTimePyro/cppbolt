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
        # Cargo versions place dep-info in different target subdirectories.
        dep_info = "\n".join(dep.read_text() for dep in Path(target).rglob("*.d"))
    sources = {path.relative_to(root).as_posix() for path in (root / "src").rglob("*.rs")}
    compiled = {source for source in sources if source in dep_info}
    for path in sorted(sources - compiled):
        print(f"Source file not reached by Cargo: {path}")
    return int(not sources.issubset(compiled))


if __name__ == "__main__":
    raise SystemExit(main())
