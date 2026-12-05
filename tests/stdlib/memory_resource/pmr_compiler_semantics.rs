use crate::common;

use common::{compile_err, run as run_wasm};

use super::native::run_native;
use std::process::Command;

#[test]
fn adl_template_positive_and_native_parity() -> Result<(), String> {
    let src = r#"
#include <cstdio>

namespace assoc {
  template <class T>
  struct Tag { T v; };

  template <class T>
  int probe(const Tag<T>& t) { return t.v + 10; }

  template <class T>
  bool operator==(const Tag<T>& a, const Tag<T>& b) { return a.v == b.v; }
}

template <class X>
int call_probe(const X& x, const X& y) {
  return probe(x) + ((x == y) ? 1 : 0);
}

int main() {
  assoc::Tag<int> a{5}, b{5}, c{6};
  std::printf("%d %d\n", call_probe(a, b), call_probe(a, c));
  return 0;
}
"#;
    let wasm_out = run_wasm(src)?;
    assert_eq!(wasm_out, "16 15\n");
    for compiler in ["g++", "clang++"] {
        let mut cmd = Command::new(compiler);
        cmd.arg("-O1");
        assert_eq!(run_native(src, cmd)?, wasm_out);
    }
    Ok(())
}

#[test]
fn adl_template_negative_isolation() -> Result<(), String> {
    // 1. Unrelated namespace template must NOT be found via ADL.
    compile_err(
        r#"
namespace ns_a { struct S { int v; }; }
namespace ns_b { template <class T> int probe(const T& x) { return x.v; } }
template <class X> int call_it(const X& x) { return probe(x); }
int main() { ns_a::S s{1}; return call_it(s); }
"#,
    )?;

    // 2. Qualified call must NOT trigger ADL into another namespace.
    compile_err(
        r#"
namespace ns_a { struct S { int v; }; template <class T> int probe(const T& x) { return x.v; } }
namespace ns_b { int dummy() { return 0; } }
template <class X> int call_it(const X& x) { return ns_b::probe(x); }
int main() { ns_a::S s{1}; return call_it(s); }
"#,
    )?;

    // 3. Nested detail namespace is NOT an associated namespace of enclosing ns_a::S.
    compile_err(
        r#"
namespace ns_a {
  struct S { int v; };
  namespace detail { template <class T> int probe(const T& x) { return x.v; } }
}
template <class X> int call_it(const X& x) { return probe(x); }
int main() { ns_a::S s{1}; return call_it(s); }
"#,
    )?;

    // 4. Fundamental types have no associated namespace.
    compile_err(
        r#"
namespace ns_b { template <class T> int probe(const T& x) { return x; } }
template <class X> int call_it(const X& x) { return probe(x); }
int main() { return call_it(42); }
"#,
    )?;
    Ok(())
}

#[test]
fn nested_alias_template_converting_ctor_and_partial_spec_injected_name() -> Result<(), String> {
    let src = r#"
#include <cstdio>

template <class T>
struct Outer {
  template <class U>
  using Inner = U*;
};

template <class T>
struct PtrBox {
  T* ptr;
  PtrBox(T* p) : ptr(p) {}
};

int take_box(PtrBox<int> b) { return *b.ptr; }

template <class T>
struct PartialSelf {
  int v;
};

template <class T>
struct PartialSelf<T*> {
  T val;
  PartialSelf(T x) : val(x) {}
  PartialSelf clone() const { return PartialSelf(val + 1); }
};

int main() {
  int x = 41;
  Outer<double>::Inner<int> p = &x;
  int got = take_box(p);
  PartialSelf<int*> ps(7);
  PartialSelf<int*> ps2 = ps.clone();
  std::printf("%d %d\n", got, ps2.val);
  return 0;
}
"#;
    let wasm_out = run_wasm(src)?;
    assert_eq!(wasm_out, "41 8\n");
    for compiler in ["g++", "clang++"] {
        let mut cmd = Command::new(compiler);
        cmd.arg("-O1");
        assert_eq!(run_native(src, cmd)?, wasm_out);
    }

    // Nested alias template name must NOT leak into global scope.
    compile_err(
        r#"
template <class T>
struct Outer {
  template <class U>
  using LeakedAlias = U*;
};
int main() {
  LeakedAlias<int> p = nullptr;
  return p == nullptr ? 0 : 1;
}
"#,
    )?;
    Ok(())
}

#[test]
fn empty_copy_list_rejects_explicit_default_constructor() -> Result<(), String> {
    for source in [
        "struct Tag { explicit Tag() {} }; Tag tag = {}; int main() {}",
        "struct Tag { explicit Tag() {} }; int main() { Tag tag = {}; }",
        "struct Tag { explicit Tag() {} }; struct Holder { Tag tag = {}; }; int main() { Holder h; }",
        "#include <memory>\nstd::allocator_arg_t tag = {}; int main() {}",
    ] {
        assert!(compile_err(source)?.contains("explicit in copy-list-initialization"));
    }
    run_wasm(
        "struct Tag { explicit Tag() {} }; struct Holder { Tag tag{}; }; int main() { Tag tag{}; Holder h; }",
    )?;
    Ok(())
}
