use crate::common;

use common::run;

#[test]
fn header_is_self_contained() -> Result<(), String> {
    let out = run(r#"
#include <stack>

int main() {
    std::deque<int> d = {1, 2};
    std::stack<int> s(d);
    std::initializer_list<int> il = {1};
    std::allocator<int> a;
    std::stack<int> s2(a);
    static_assert(std::uses_allocator<std::stack<int>, std::allocator<int> >::value, "");
    swap(s, s2);
    return s2.size() == 2 && il.size() == 1 ? 0 : 1;
}
"#)?;
    assert_eq!(out, "");
    Ok(())
}

#[test]
fn lifo_semantics_with_vector_and_deque() -> Result<(), String> {
    let out = run(r#"
#include <cstdio>
#include <stack>
#include <vector>

int main() {
    std::stack<int> s;
    for (int i = 0; i < 4; ++i) s.push(i);
    int order = 0;
    int expected = 3;
    while (!s.empty()) {
        order = order * 10 + s.top();
        if (s.top() != expected) return 1;
        --expected;
        s.pop();
    }
    std::stack<int, std::vector<int> > sv;
    sv.push(7);
    sv.emplace(8);
    std::printf("order=%d vtop=%d size=%d\n", order, sv.top(), (int)sv.size());
    return 0;
}
"#)?;
    assert_eq!(out, "order=3210 vtop=8 size=2\n");
    Ok(())
}

#[test]
fn ctad_deduces_container_and_allocator() -> Result<(), String> {
    let out = run(r#"
#include <cstdio>
#include <deque>
#include <stack>
#include <type_traits>

int main() {
    std::deque<int> d = {1, 2, 3};
    std::allocator<int> a;
    std::stack s(d);
    std::stack sa(d, a);
    std::stack sc(s);
    std::stack sca(s, a);
    std::printf("container=%d alloc=%d copy=%d copy_alloc=%d\n",
        std::is_same<decltype(s), std::stack<int, std::deque<int> > >::value,
        std::is_same<decltype(sa), std::stack<int, std::deque<int> > >::value,
        std::is_same<decltype(sc), std::stack<int, std::deque<int> > >::value,
        std::is_same<decltype(sca), std::stack<int, std::deque<int> > >::value);
    return 0;
}
"#)?;
    assert_eq!(out, "container=1 alloc=1 copy=1 copy_alloc=1\n");
    Ok(())
}
