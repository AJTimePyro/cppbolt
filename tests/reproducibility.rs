//! Repeated compiles of one source must produce identical Wasm.
//!
//! Compiler-internal maps use the fixed-seed hasher from
//! [`cppbolt::collections`], so hash-map iteration order cannot leak into
//! codegen. Each `std::collections::HashMap` instance gets a different random
//! seed within one process, so this test fails as soon as a randomly seeded
//! map returns to an output-affecting path.

const FIXTURES: &[&str] = &[
    "tests/cxx17/templates/classes/nested_ns_destructor.cpp",
    "tests/cxx17/library/queue/queue_basic.cpp",
];

fn compile_fixture(path: &str) -> Result<Vec<u8>, String> {
    let source = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    cppbolt::compile(&source).map_err(|error| error.to_string())
}

#[test]
fn repeated_compiles_are_byte_identical() -> Result<(), String> {
    for fixture in FIXTURES {
        let first = compile_fixture(fixture)?;
        for run in 1..2 {
            assert_eq!(compile_fixture(fixture)?, first, "{fixture} run {run}");
        }
    }
    Ok(())
}
