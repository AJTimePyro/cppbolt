use crate::common::run_cpp;

/// Runs `body` inside main and fails if the heap grew by more than a few pages.
/// A leaked heap temporary shows up as four pages per iteration of the 16 KiB
/// payload below.
fn assert_bounded_heap(body: &str) -> Result<(), String> {
    let source = format!(
        r#"
struct S {{
    char pad[16384];
    int v;
    S(int x) : v(x) {{ if (x < 0) throw 1; }}
    S(const S& o) : v(o.v) {{ if (v < 0) throw 1; }}
}};
struct T {{ int v; }};
struct C {{
    char pad[16384];
    C(const T& t) {{ if (t.v < 0) throw 1; }}
}};
S make_braced() {{ return {{-1}}; }}
S make_copy() {{ S s(1); s.v = -1; return s; }}
C make_converted() {{ T t{{-1}}; return t; }}
void sink_ref(const S&) {{}}
void sink_val(S) {{}}
int main() {{
    int before = __builtin_wasm_memory_size(0);
    int caught = 0;
    for (int i = 0; i < 2000; ++i) {{
        try {{
{body}
        }} catch (int) {{ caught++; }}
    }}
    int after = __builtin_wasm_memory_size(0);
    if (caught != 2000) return 1;
    return after - before < 8 ? 0 : 2;
}}
"#
    );
    let (code, _) = run_cpp(&source)?;
    assert_eq!(code, 0, "heap grew or construction did not throw");
    Ok(())
}

#[test]
fn test_return_braced_init_throw_frees_buffer() -> Result<(), String> {
    assert_bounded_heap("S s = make_braced();")
}

#[test]
fn test_return_copy_throw_frees_buffer() -> Result<(), String> {
    assert_bounded_heap("make_copy();")
}

#[test]
fn test_return_converted_struct_throw_frees_buffer() -> Result<(), String> {
    assert_bounded_heap("C c = make_converted();")
}

#[test]
fn test_reference_argument_temp_throw_frees_buffer() -> Result<(), String> {
    assert_bounded_heap("sink_ref(-1);")
}

#[test]
fn test_by_value_argument_temp_throw_frees_buffer() -> Result<(), String> {
    assert_bounded_heap("S s(1); s.v = -1; sink_val(s);")
}

#[test]
fn test_scalar_new_initializer_throw_frees_allocation() -> Result<(), String> {
    let source = r#"
#include <cstdlib>
#include <new>
int allocations = 0;
int deallocations = 0;
void* operator new(std::size_t n) { ++allocations; return malloc(n ? n : 1); }
void operator delete(void* p) noexcept { ++deallocations; free(p); }
int throwing() { throw 1; }
int main() {
    int caught = 0;
    for (int i = 0; i < 100; ++i) {
        try { int* p = new int(throwing()); (void)p; } catch (int) { caught++; }
    }
    if (caught != 100) return 1;
    if (allocations != deallocations) return 2;
    return 0;
}
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(
        code, 0,
        "operator delete was not called when the initializer threw"
    );
    Ok(())
}
