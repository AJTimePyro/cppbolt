#include <cstdio>
#include <deque>
#include <memory>
#include <stdexcept>
#include <vector>

int main() {
    int failures = 0;

    // constructors and assignment
    std::deque<int> a;
    if (!a.empty()) ++failures;
    std::deque<int> b(4);
    if (b.size() != 4 || b[0] != 0) ++failures;
    std::deque<int> c(3, 7);
    if (c.size() != 3 || c.front() != 7 || c.back() != 7) ++failures;
    int raw[] = {1, 2, 3, 4, 5};
    std::deque<int> d(raw, raw + 5);
    if (d.size() != 5 || d[2] != 3) ++failures;
    std::deque<int> e = {9, 8, 7};
    if (e.size() != 3 || e[1] != 8) ++failures;
    std::deque<int> f(d);
    if (f != d) ++failures;
    std::deque<int> g(static_cast<std::deque<int>&&>(f));
    if (f.size() != 0 || g.size() != 5) ++failures;
    std::deque<int> h;
    h = d;
    if (h != d) ++failures;
    h = {4, 5};
    if (h.size() != 2 || h[0] != 4) ++failures;

    // modifiers
    std::deque<int> q;
    for (int i = 0; i < 6; ++i) q.push_back(i * 10);
    q.push_front(-1);
    if (q.size() != 7 || q.front() != -1) ++failures;
    q.insert(q.begin() + 3, 99);
    if (q[3] != 99 || q.size() != 8) ++failures;
    q.insert(q.begin() + 2, 3, 5);
    if (q.size() != 11 || q[2] != 5 || q[3] != 5 || q[4] != 5) ++failures;
    q.emplace(q.begin() + 1, 42);
    if (q[1] != 42) ++failures;
    q.erase(q.begin() + 1);
    if (q.size() != 11) ++failures;
    q.erase(q.begin() + 1, q.begin() + 4);
    if (q.size() != 8) ++failures;
    q.resize(10, -1);
    if (q.size() != 10 || q.back() != -1) ++failures;
    q.resize(2);
    if (q.size() != 2) ++failures;
    q.pop_front();
    q.pop_back();
    if (q.size() != 0) ++failures;

    std::printf("deque_basic=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
