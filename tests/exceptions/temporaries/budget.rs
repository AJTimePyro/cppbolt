use crate::common::run_cpp;

#[test]
fn test_more_than_64_locals_with_destructors_compile_and_run() -> Result<(), String> {
    let mut source = String::from(
        "static int destroyed = 0; struct S { ~S() { destroyed++; } }; int main() {\n",
    );
    for i in 0..65 {
        source.push_str(&format!("    S s{i};\n"));
    }
    source.push_str("    return destroyed == 0 ? 0 : 1;\n}\n");
    let (code, _) = run_cpp(&source)?;
    assert_eq!(code, 0);
    Ok(())
}

#[test]
fn test_more_than_64_locals_plus_temp_compile_and_run() -> Result<(), String> {
    let mut source = String::from(
        "static int destroyed = 0; struct S { int v; S(int x):v(x){} ~S(){ destroyed += v; } }; void sink(S s) {} int main() {\n",
    );
    for i in 0..64 {
        source.push_str(&format!("    S s{i}(1);\n"));
    }
    source.push_str("    sink(S(1));\n    return destroyed >= 1 ? 0 : 1;\n}\n");
    let (code, _) = run_cpp(&source)?;
    assert_eq!(code, 0);
    Ok(())
}

#[test]
fn test_more_than_64_sequential_temporaries_compile_and_run() -> Result<(), String> {
    let mut source = String::from(
        "struct S { int v; S(int x) : v(x) {} ~S() {} }; int sum = 0; void sink(S s) { sum += s.v; } int main() {\n",
    );
    for i in 0..100 {
        source.push_str(&format!("    sink(S({i}));\n"));
    }
    source.push_str("    return sum == 4950 ? 0 : 1;\n}\n");
    let (code, _) = run_cpp(&source)?;
    assert_eq!(code, 0);
    Ok(())
}

#[test]
fn test_recycled_temporary_slot_zeroed_after_destruction() -> Result<(), String> {
    let source = r#"
#include <cstdio>

struct Item {
    int val;
    ~Item() {
        std::printf("~Item(%d) ", val);
    }
};

Item make_item(int x) {
    return Item{x};
}

int main() {
    make_item(10);
    make_item(20);
    std::printf("Done");
    return 0;
}
"#;
    let (code, stdout) = run_cpp(source)?;
    assert_eq!(code, 0);
    assert_eq!(stdout.trim(), "~Item(10) ~Item(20) Done");
    Ok(())
}
