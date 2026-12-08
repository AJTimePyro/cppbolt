//! `<climits>` / `<limits.h>` compile checks.

#[test]
fn climits_and_limits_h_compile() -> Result<(), cppbolt::CompileError> {
    cppbolt::compile("#include <climits>\n#include <limits.h>\nint main() { return CHAR_BIT; }")?;
    Ok(())
}
