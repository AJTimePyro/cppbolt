#include <cstdio>
#include <deque>
#include <queue>
#include <type_traits>
#include <vector>

using std::allocator;
using std::deque;

struct VoidEmplaceContainer {
    deque<int> d;
    typedef int value_type;
    typedef int& reference;
    typedef const int& const_reference;
    typedef size_t size_type;
    bool empty() const { return d.empty(); }
    size_type size() const { return d.size(); }
    int& front() { return d.front(); }
    const int& front() const { return d.front(); }
    int& back() { return d.back(); }
    const int& back() const { return d.back(); }
    void push_back(int v) { d.push_back(v); }
    void pop_front() { d.pop_front(); }
    void emplace_back(int v) { d.push_back(v); }
};

struct QueueSub : std::queue<int, deque<int, allocator<int> > > {
    int peek_front() { return this->c.front(); }
};

int main() {
    int failures = 0;

    std::queue<int> q;
    for (int i = 0; i < 100; ++i) q.push(i);
    if (q.size() != 100 || q.front() != 0 || q.back() != 99) ++failures;
    q.pop();
    if (q.front() != 1) ++failures;
    q.emplace(123);
    if (q.back() != 123) ++failures;

    std::queue<int, std::vector<int> > qv;
    qv.push(1);
    qv.push(2);
    if (qv.front() != 1 || qv.back() != 2) ++failures;

    // emplace is decltype(auto): a void emplace_back yields void.
    std::queue<int, VoidEmplaceContainer> qvc;
    if (!std::is_same<decltype(qvc.emplace(1)), void>::value) ++failures;

    QueueSub qs;
    qs.push(7);
    if (qs.peek_front() != 7) ++failures;

    std::queue<int> a, b;
    a.push(1);
    b.push(1);
    if (!(a == b) || a != b) ++failures;
    b.push(2);
    if (!(a < b) || !(b > a) || !(a <= b) || !(b >= a)) ++failures;
    a.swap(b);
    if (a.size() != 2 || b.size() != 1) ++failures;
    swap(a, b);
    if (a.size() != 1) ++failures;

    if (!std::uses_allocator<std::queue<int>, std::allocator<int> >::value) ++failures;

    std::queue<int> cq(std::deque<int>(3, 9));
    if (cq.size() != 3 || cq.front() != 9) ++failures;

    // Default constructor conditional noexcept and allocator-extended constructors.
    if (!noexcept(std::queue<int>())) ++failures;
    std::allocator<int> qalloc;
    std::queue<int> qa1(qalloc);
    qa1.push(11);
    std::queue<int> qa2(qa1, qalloc);
    std::queue<int> qa3(std::deque<int>(2, 5), qalloc);
    std::deque<int> qsrc = {8, 9};
    std::queue<int> qa4(qsrc, qalloc);
    std::queue<int> qa5(std::move(qa1), qalloc);
    if (qa2.front() != 11 || qa3.size() != 2 || qa4.back() != 9 || qa5.front() != 11) ++failures;

    // Both C++17 CTAD guides.
    std::deque<int> dq = {1, 2, 3};
    std::queue q1(dq);
    if (!std::is_same<decltype(q1), std::queue<int, std::deque<int> > >::value) ++failures;
    std::queue q2(dq, std::allocator<int>());
    if (!std::is_same<decltype(q2), std::queue<int, std::deque<int> > >::value) ++failures;

    std::printf("queue_basic=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
