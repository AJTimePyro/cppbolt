//! Execution tests pinning bugs fixed from `playground/cppbolt_bugs.md`.

use crate::common;
use common::run;

#[test]
fn vector_push_back_string_literal() -> Result<(), String> {
    let out = run(
        r#"#include <iostream>
#include <string>
#include <vector>
int main() {
    std::vector<std::string> v;
    v.push_back("b");
    std::cout << "[" << v[0] << "]" << v[0].size();
    return 0;
}"#,
    )?;
    assert_eq!(out, "[b]1");
    Ok(())
}

#[test]
fn vector_push_back_int_to_double() -> Result<(), String> {
    let out = run(
        r#"#include <iostream>
#include <vector>
int main() {
    std::vector<double> v;
    int x = 5;
    v.push_back(x);
    std::cout << v[0];
    return 0;
}"#,
    )?;
    assert_eq!(out, "5");
    Ok(())
}

#[test]
fn vector_push_back_nested_init_list() -> Result<(), String> {
    let out = run(
        r#"#include <iostream>
#include <vector>
int main() {
    std::vector<std::vector<int>> res;
    res.push_back({1, 2});
    std::cout << res[0][0] << "," << res[0][1];
    return 0;
}"#,
    )?;
    assert_eq!(out, "1,2");
    Ok(())
}
