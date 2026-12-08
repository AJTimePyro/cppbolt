#[path = "../exceptions/common.rs"]
mod common;

mod memory;
mod memory_resource;
mod vector;
mod climits;
mod regressions;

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

#[test]
fn bits_stdcpp_includes_available_headers() -> Result<(), String> {
    let out = common::run(
        r#"#include <bits/stdc++.h>
int main() {
    std::vector<int> v = {3, 1, 2};
    std::sort(v.begin(), v.end());
    std::cout << v[0] << " " << CHAR_BIT << "\n";
    return 0;
}"#,
    )?;
    assert_eq!(out, "1 8\n");
    Ok(())
}
