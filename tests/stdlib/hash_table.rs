//! Compile-fail checks for the set node handle.

use crate::common;

#[test]
fn set_node_handle_omits_map_accessors() -> Result<(), String> {
    for accessor in ["key", "mapped"] {
        let source = format!(
            r#"#include <unordered_set>
int main() {{
    std::unordered_set<int>::node_type node;
    (void)node.{accessor}();
}}
"#
        );
        common::assert_compile_error(&source, &format!("No member named '{accessor}'"))?;
    }
    Ok(())
}
