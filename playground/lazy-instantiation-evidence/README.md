# Lazy template-argument instantiation: preserved evidence

Artifacts from the investigation recorded in
[2026-12-20-conjunction-disjunction-lazy-instantiation-research.md](../2026-12-20-conjunction-disjunction-lazy-instantiation-research.md),
copied here because `/tmp` is ephemeral. Paths in the logs refer to
`/tmp/opencode/codex`.

- `prototype.diff` - experimental patch (identity-only formation, deferral in
  argument/alias/static-member/variable paths, base tracing). Not production
  code; the prototype added no repository commit.
- `baseline-cxx17.log`, `prototype-cxx17.log`, `corpus-replay.tsv` - `cxx17`
  group runs: baseline 468/468, guarded prototype 360/468, replay statuses for
  the 108 prototype failures.
- `baseline-probes-final.log`, `prototype-probes-final.log`,
  `args-only-probes.log` - probe matrix for baseline, prototype and the
  argument-only variant.
- `trace-eager.log`, `trace-deferred.log` - instrumented resolution traces for
  the unused-alias reproducer.
- `probes/` - probe sources; `upstream/semantic-boundaries.cpp` - native
  semantic boundary checks (GCC 16.2.1, Clang 23.1.7).
- `matrix.py`, `make-probes.py`, `replay.py`, `prototype.py`,
  `prototype-value-paths.py`, `triage.py`, `run.cjs` - harness scripts.
- `sources.md` - primary-source references.

## Baseline

Recorded on `fix/codegen-abi-and-scope` at `fa4ac50` (clean worktree):

| Run | Result |
|---|---|
| Full corpus | 1527/1527 |
| `cxx17` group | 468/468 |

Commands:

```sh
cargo build --release
CPPBOLT_COMPILE_TIMEOUT=180s ./target/release/cppbolt-testrunner target/release/cppbolt-cli
./target/release/cppbolt-testrunner target/release/cppbolt-cli cxx17
```
