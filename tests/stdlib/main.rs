#[path = "../exceptions/common.rs"]
mod common;

mod memory;
mod memory_resource;
mod vector;
mod climits;

#[test]
fn unused_iostream_does_not_pull_in_formatted_io() -> Result<(), cppbolt::CompileError> {
    let wasm = cppbolt::compile("#include <iostream>\nint main() {}")?;
    assert!(
        wasm.len() < 8192,
        "unused iostream grew the module to {} bytes",
        wasm.len()
    );
    Ok(())
}
