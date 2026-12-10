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

    std::printf("priority_queue_basic=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
