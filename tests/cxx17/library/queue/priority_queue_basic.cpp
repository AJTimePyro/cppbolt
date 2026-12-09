#include <cstdio>
#include <deque>
#include <functional>
#include <memory>
#include <queue>
#include <type_traits>
#include <vector>

using std::allocator;
using std::less;
using std::vector;

struct PriorityQueueSub : std::priority_queue<int, vector<int, allocator<int> >, less<int> > {
    int peek_top() { return this->c.front(); }
    bool cmp(int a, int b) {
        less<int> l = this->comp;
        return l(a, b);
    }
};

struct DefaultPQSub : std::priority_queue<int> {
    int peek_top() { return c.front(); }
    bool cmp(int a, int b) { return comp(a, b); }
};

int main() {
    int failures = 0;

    std::priority_queue<int> pq;
    for (int i = 0; i < 100; ++i) pq.push((i * 37) % 100);
    if (pq.top() != 99 || pq.size() != 100) ++failures;
    int prev = pq.top();
    pq.pop();
    if (pq.top() > prev) ++failures;
    pq.emplace(1000);
    if (pq.top() != 1000) ++failures;

    std::priority_queue<int, std::deque<int>, std::greater<int> > pqd;
    pqd.push(3);
    pqd.push(1);
    pqd.push(2);
    if (pqd.top() != 1) ++failures;

    int raw[] = {5, 1, 4, 2, 3};
    std::priority_queue<int> pqr(raw, raw + 5);
    if (pqr.top() != 5 || pqr.size() != 5) ++failures;

    PriorityQueueSub pqs;
    pqs.push(4);
    pqs.push(9);
    pqs.push(2);
    if (pqs.peek_top() != 9 || !pqs.cmp(2, 4)) ++failures;
    DefaultPQSub dps;
    dps.push(6);
    if (dps.peek_top() != 6 || !dps.cmp(1, 2)) ++failures;

    // Move-only elements with a lambda comparator.
    auto cmp = [](const std::unique_ptr<int>& x, const std::unique_ptr<int>& y) { return *x < *y; };
    std::priority_queue<std::unique_ptr<int>, std::vector<std::unique_ptr<int> >, decltype(cmp)> pqm(cmp);
    pqm.push(std::make_unique<int>(3));
    pqm.emplace(std::make_unique<int>(7));
    pqm.push(std::make_unique<int>(5));
    if (*pqm.top() != 7) ++failures;

    std::priority_queue<int> pa, pb;
    pa.push(1);
    pb.push(2);
    pa.swap(pb);
    if (pa.top() != 2 || pb.top() != 1) ++failures;
    swap(pa, pb);
    if (pa.top() != 1) ++failures;

    if (!std::uses_allocator<std::priority_queue<int>, std::allocator<int> >::value) ++failures;

    // Allocator-extended constructors.
    std::allocator<int> palloc;
    std::priority_queue<int> pqa1(palloc);
    std::priority_queue<int> pqa2(std::less<int>(), palloc);
    std::vector<int> pvec = {3, 8, 1};
    std::priority_queue<int> pqa3(std::less<int>(), pvec, palloc);
    std::priority_queue<int> pqa4(pqa3, palloc);
    std::priority_queue<int> pqa5(std::less<int>(), std::vector<int>{4, 9}, palloc);
    std::priority_queue<int> pqa6(std::move(pqa4), palloc);
    std::priority_queue<int> pqa7(raw, raw + 5, palloc);
    std::priority_queue<int> pqa8(raw, raw + 5, std::less<int>(), palloc);
    std::priority_queue<int> pqa9(raw, raw + 5, std::less<int>(), pvec, palloc);
    std::priority_queue<int> pqa10(raw, raw + 5, std::less<int>(), std::vector<int>{10}, palloc);
    if (!pqa1.empty() || !pqa2.empty() || pqa3.top() != 8 || pqa5.top() != 9 ||
        pqa6.top() != 8 || pqa7.top() != 5 || pqa8.top() != 5 || pqa9.top() != 8 ||
        pqa10.top() != 10)
        ++failures;

    // C++17 CTAD guides.
    std::less<int> comp;
    std::vector<int> vec = {1, 2, 3};
    std::priority_queue g1(comp, vec);
    if (!std::is_same<decltype(g1), std::priority_queue<int, std::vector<int>, std::less<int> > >::value) ++failures;
    std::priority_queue g2(raw, raw + 5);
    if (!std::is_same<decltype(g2), std::priority_queue<int, std::vector<int>, std::less<int> > >::value) ++failures;
    std::allocator<int> alloc;
    std::priority_queue g3(comp, vec, alloc);
    if (!std::is_same<decltype(g3), std::priority_queue<int, std::vector<int>, std::less<int> > >::value) ++failures;
    std::priority_queue g4(raw, raw + 5, alloc);
    if (!std::is_same<decltype(g4), std::priority_queue<int, std::vector<int, std::allocator<int> >, std::less<int> > >::value || g4.top() != 5) ++failures;
    std::priority_queue g5(raw, raw + 5, std::greater<int>(), alloc);
    if (!std::is_same<decltype(g5), std::priority_queue<int, std::vector<int, std::allocator<int> >, std::greater<int> > >::value || g5.top() != 1) ++failures;

    std::printf("priority_queue_basic=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
