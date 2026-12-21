use crate::common;

use common::run;

#[test]
fn queue_fifo_and_priority_order() -> Result<(), String> {
    let out = run(r#"
#include <cstdio>
#include <queue>

int main() {
    std::queue<int> q;
    for (int i = 0; i < 5; ++i) q.push(i);
    q.pop();
    q.emplace(9);
    std::printf("q front=%d back=%d size=%d\n", q.front(), q.back(), (int)q.size());

    std::priority_queue<int> pq;
    int raw[] = {4, 1, 7, 2};
    for (int i = 0; i < 4; ++i) pq.push(raw[i]);
    pq.pop();
    pq.emplace(6);
    std::printf("pq top=%d size=%d\n", pq.top(), (int)pq.size());
    return 0;
}
"#)?;
    assert_eq!(out, "q front=1 back=9 size=5\npq top=6 size=4\n");
    Ok(())
}

#[test]
fn ctad_iterator_allocator_guides() -> Result<(), String> {
    let out = run(r#"
#include <cstdio>
#include <queue>
#include <vector>
#include <type_traits>

int main() {
    int raw[] = {5, 1, 4, 2, 3};
    std::allocator<int> alloc;
    std::priority_queue g4(raw, raw + 5, alloc);
    std::printf("g4=%d top=%d\n",
        std::is_same<decltype(g4), std::priority_queue<int, std::vector<int, std::allocator<int> >, std::less<int> > >::value,
        g4.top());
    return 0;
}
"#)?;
    assert_eq!(out, "g4=1 top=5\n");
    Ok(())
}

#[test]
fn ctad_deduces_container_and_allocator() -> Result<(), String> {
    let out = run(r#"
#include <cstdio>
#include <deque>
#include <queue>
#include <type_traits>

int main() {
    std::deque<int> d = {1, 2, 3};
    std::allocator<int> a;
    std::queue q(d);
    std::queue qa(q, a);
    std::queue qm(static_cast<std::queue<int>&&>(q), a);
    std::priority_queue p(d.begin(), d.end());
    std::printf("queue=%d alloc=%d move=%d priority=%d\n",
        std::is_same<decltype(q), std::queue<int, std::deque<int> > >::value,
        std::is_same<decltype(qa), std::queue<int, std::deque<int> > >::value,
        std::is_same<decltype(qm), std::queue<int, std::deque<int> > >::value,
        std::is_same<decltype(p), std::priority_queue<int, std::vector<int>, std::less<int> > >::value);
    return 0;
}
"#)?;
    assert_eq!(out, "queue=1 alloc=1 move=1 priority=1\n");
    Ok(())
}
