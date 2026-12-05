use crate::common::run_cpp;

#[test]
fn vector_rejects_null_from_allocator() -> Result<(), String> {
    let source = r#"
#include <cstdio>
#include <vector>
#include <stdexcept>

struct NullAlloc {
    typedef int value_type;
    typedef size_t size_type;
    typedef ptrdiff_t difference_type;
    typedef int* pointer;
    typedef const int* const_pointer;
    typedef int& reference;
    typedef const int& const_reference;
    typedef false_type propagate_on_container_move_assignment;
    typedef false_type propagate_on_container_copy_assignment;
    typedef false_type propagate_on_container_swap;
    typedef false_type is_always_equal;
    NullAlloc() {}
    pointer allocate(size_type) { return 0; }
    void deallocate(pointer, size_type) {}
    size_type max_size() const { size_type m = 0; --m; return m / sizeof(int); }
};

int main() {
    std::vector<int, NullAlloc> v;
    try {
        v.push_back(1);
        std::printf("NO THROW\n");
    } catch (const std::length_error&) {
        std::printf("length_error size=%d\n", (int)v.size());
    }
    return 0;
}
"#;
    let (code, stdout) = run_cpp(source)?;
    assert_eq!(code, 0, "unexpected exit code {code}: {stdout}");
    assert_eq!(stdout, "length_error size=0\n");
    Ok(())
}

#[test]
fn vector_bool_range_construction_releases_partial_storage() -> Result<(), String> {
    let (code, stdout) = run_cpp(include_str!("vector_bool_range.cpp"))?;
    assert_eq!(code, 0, "unexpected exit code {code}: {stdout}");
    Ok(())
}
