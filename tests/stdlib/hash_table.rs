//! Direct tests for `__hash_table_impl` unique helpers and `__set_node_handle`.

use crate::common;

#[test]
fn hash_table_impl_unique_helpers() -> Result<(), String> {
    let out = common::run(
        r#"#include <cstdio>
#include <detail/containers/hash_table.h>
#include <functional>
#include <memory>

int main() {
    using Table = std::__hash_table_impl<int, std::hash<int>, std::equal_to<int>, std::allocator<int>>;
    Table t;
    t.__emplace_unique(10);
    t.__emplace_unique(20);
    t.__emplace_unique(30);
    t.__emplace_unique(20);

    const Table& ct = t;
    std::printf("size=%d\n", (int)ct.size());
    std::printf("count=%d %d %d\n", (int)ct.__count_unique(10), (int)ct.__count_unique(20),
                (int)ct.__count_unique(99));

    auto r1 = t.__equal_range_unique(20);
    auto r1_next = r1.first;
    ++r1_next;
    auto r_miss = t.__equal_range_unique(99);
    std::printf("range=%d %d %d\n", r1.first != t.end() && *r1.first == 20, r1_next == r1.second,
                r_miss.first == t.end() && r_miss.second == t.end());

    auto cr1 = ct.__equal_range_unique(30);
    auto cr1_next = cr1.first;
    ++cr1_next;
    auto cr_miss = ct.__equal_range_unique(42);
    std::printf("crange=%d %d %d\n", cr1.first != ct.end() && *cr1.first == 30, cr1_next == cr1.second,
                cr_miss.first == ct.end() && cr_miss.second == ct.end());

    std::printf("erase=%d %d %d\n", (int)t.__erase_unique(20), (int)t.__erase_unique(20),
                (int)t.size());
    std::printf("after=%d %d\n", (int)ct.__count_unique(20), (int)ct.__count_unique(10));
    return 0;
}
"#,
    )?;
    assert_eq!(
        out,
        "size=3\ncount=1 1 0\nrange=1 1 1\ncrange=1 1 1\nerase=1 0 2\nafter=0 1\n"
    );
    Ok(())
}

#[test]
fn set_node_handle_basics() -> Result<(), String> {
    let out = common::run(
        r#"#include <cstdio>
#include <detail/containers/hash_table.h>
#include <detail/containers/node_handle.h>
#include <functional>
#include <memory>
#include <type_traits>

int main() {
    using Table = std::__hash_table_impl<int, std::hash<int>, std::equal_to<int>, std::allocator<int>>;
    using SetNode = std::__set_node_handle<Table::__node, std::allocator<int>>;
    using InsertReturn = std::__insert_return_type<Table::iterator, SetNode>;
    static_assert(std::is_same<SetNode::value_type, int>::value, "set node value_type");

    SetNode empty;
    std::printf("empty=%d bool=%d\n", (int)empty.empty(), (int)(bool)empty);

    Table t;
    t.__emplace_unique(1);
    t.__emplace_unique(2);

    SetNode nh = t.__node_handle_extract<SetNode>(1);
    const SetNode& cnh = nh;
    std::printf("extracted=%d bool=%d val=%d alloc=%d size=%d\n", (int)nh.empty(), (int)(bool)nh,
                cnh.value(), (int)(nh.get_allocator() == std::allocator<int>()), (int)t.size());

    cnh.value() = 42;
    SetNode moved(static_cast<SetNode&&>(nh));
    std::printf("move_ctor src_empty=%d val=%d\n", (int)nh.empty(), moved.value());

    SetNode assigned;
    assigned = static_cast<SetNode&&>(moved);
    std::printf("move_assign src_empty=%d val=%d\n", (int)moved.empty(), assigned.value());

    SetNode nh2 = t.__node_handle_extract<SetNode>(2);
    assigned.swap(nh2);
    std::printf("member_swap a=%d b=%d\n", assigned.value(), nh2.value());

    using std::swap;
    swap(assigned, nh2);
    std::printf("adl_swap a=%d b=%d\n", assigned.value(), nh2.value());

    assigned.swap(empty);
    std::printf("swap_empty a_empty=%d e_val=%d\n", (int)assigned.empty(), empty.value());

    InsertReturn ir;
    t.__node_handle_insert_unique(static_cast<SetNode&&>(empty), ir);
    std::printf("reinserted=%d count42=%d count1=%d\n", (int)ir.inserted,
                (int)t.__count_unique(42), (int)t.__count_unique(1));
    return 0;
}
"#,
    )?;
    assert_eq!(
        out,
        "empty=1 bool=0\nextracted=0 bool=1 val=1 alloc=1 size=1\nmove_ctor src_empty=1 val=42\nmove_assign src_empty=1 val=42\nmember_swap a=2 b=42\nadl_swap a=42 b=2\nswap_empty a_empty=1 e_val=42\nreinserted=1 count42=1 count1=0\n"
    );
    Ok(())
}

#[test]
fn set_node_handle_omits_map_accessors() {
    let key_src = r#"#include <detail/containers/hash_table.h>
#include <detail/containers/node_handle.h>
#include <functional>
#include <memory>
int main() {
    using Table = std::__hash_table_impl<int, std::hash<int>, std::equal_to<int>, std::allocator<int>>;
    using SetNode = std::__set_node_handle<Table::__node, std::allocator<int>>;
    SetNode nh;
    (void)nh.key();
}
"#;
    let key_err = cppbolt::compile(key_src)
        .expect_err("__set_node_handle must not expose key()");
    assert!(
        key_err.to_string().contains("No member named 'key'"),
        "unexpected error for key(): {key_err}"
    );

    let mapped_src = r#"#include <detail/containers/hash_table.h>
#include <detail/containers/node_handle.h>
#include <functional>
#include <memory>
int main() {
    using Table = std::__hash_table_impl<int, std::hash<int>, std::equal_to<int>, std::allocator<int>>;
    using SetNode = std::__set_node_handle<Table::__node, std::allocator<int>>;
    SetNode nh;
    (void)nh.mapped();
}
"#;
    let mapped_err = cppbolt::compile(mapped_src)
        .expect_err("__set_node_handle must not expose mapped()");
    assert!(
        mapped_err.to_string().contains("No member named 'mapped'"),
        "unexpected error for mapped(): {mapped_err}"
    );
}
