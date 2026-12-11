#!/usr/bin/env python3
"""Every compiler-internal map must use the deterministic aliases.

`std::collections::HashMap` and `HashSet` seed their hasher randomly per
process, which makes iteration order (and therefore emitted Wasm)
non-reproducible. Import `crate::collections::{HashMap, HashSet}` instead.
"""

import re
import sys
from pathlib import Path

ALLOWED = {Path("src/collections.rs")}
IMPORT_ALIAS = re.compile(r"std::collections\s+as\b")


def main() -> int:
    root = Path(__file__).resolve().parents[1]
    offenders = []
    for path in sorted((root / "src").rglob("*.rs")):
        rel = path.relative_to(root)
        if rel in ALLOWED:
            continue
        for number, line in enumerate(path.read_text().splitlines(), 1):
            if "std::collections" not in line:
                continue
            if (
                "::*" in line
                or "HashMap" in line
                or "HashSet" in line
                or IMPORT_ALIAS.search(line)
            ):
                offenders.append(f"{rel}:{number}: {line.strip()}")
    if offenders:
        print("Non-deterministic standard maps found (use crate::collections):")
        for offender in offenders:
            print(f"  {offender}")
        return 1
    print("SUCCESS: compiler maps use the deterministic aliases.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
