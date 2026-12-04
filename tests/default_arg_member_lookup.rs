//! Regression: default arguments in class member declarations must be
//! evaluated in the class scope.

#[path = "exceptions/common.rs"]
mod common;

use common::run;

#[test]
fn private_static_member_default_arg() -> Result<(), String> {
    let src = r#"#include <cstdio>
struct S {
private:
    static constexpr int kAlign = 16;
public:
    static int f(int a = kAlign) { return a; }
};
int main() { std::printf("%d\n", S::f()); }"#;
    assert_eq!(run(src)?, "16\n");
    Ok(())
}

#[test]
fn public_static_member_default_arg() -> Result<(), String> {
    let src = r#"#include <cstdio>
struct S {
    static constexpr int k = 7;
    static int f(int a = k) { return a; }
};
int main() { std::printf("%d\n", S::f()); }"#;
    assert_eq!(run(src)?, "7\n");
    Ok(())
}

#[test]
fn constructor_default_arg_uses_static_member() -> Result<(), String> {
    let src = r#"#include <cstdio>
struct S {
private:
    static constexpr int k = 3;
public:
    int v;
    S(int a = k) : v(a) {}
};
int main() { std::printf("%d\n", S().v); }"#;
    assert_eq!(run(src)?, "3\n");
    Ok(())
}

#[test]
fn undeclared_default_arg_is_rejected() {
    let src = r#"struct S { static int f(int a = no_such_member); };
int main() { S::f(); }"#;
    assert!(run(src).is_err());
}
