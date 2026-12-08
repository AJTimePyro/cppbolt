//! `<climits>` / `<limits.h>` compile checks and ILP32 Wasm assertions.

use crate::common;
use common::run;

#[test]
fn climits_and_limits_h_compile() -> Result<(), cppbolt::CompileError> {
    cppbolt::compile("#include <climits>\n#include <limits.h>\nint main() { return CHAR_BIT; }")?;
    Ok(())
}

#[test]
fn limits_are_ilp32_on_wasm() -> Result<(), String> {
    let out = run(
        r#"#include <climits>
#include <cstdio>
int main() {
    std::printf("%d %d %d %d %d %d %d\n",
                (int)(LONG_MIN == (-2147483647L - 1L)),
                (int)(LONG_MAX == 2147483647L),
                (int)(ULONG_MAX == 4294967295UL),
                (int)(sizeof(LONG_MAX) == 4),
                (int)(sizeof(ULONG_MAX) == 4),
                (int)(MB_LEN_MAX == 1),
                (int)(ULLONG_MAX == 18446744073709551615ULL));
    return 0;
}"#,
    )?;
    assert_eq!(out, "1 1 1 1 1 1 1\n");
    Ok(())
}
