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

    // range insert from a vector
    std::deque<int> r;
    std::vector<int> v(raw, raw + 5);
    r.insert(r.begin(), v.begin(), v.end());
    if (r.size() != 5 || r[4] != 5) ++failures;
    r.insert(r.begin() + 2, raw, raw + 5);
    if (r.size() != 10) ++failures;

    // assign
    r.assign(raw, raw + 3);
    if (r.size() != 3 || r[2] != 3) ++failures;
    r.assign(4, 8);
    if (r.size() != 4 || r[3] != 8) ++failures;

    // iterators, reverse iteration and element access
    int total = 0;
    for (std::deque<int>::reverse_iterator it = r.rbegin(); it != r.rend(); ++it) total += *it;
    if (total != 32) ++failures;
    if (r.at(1) != 8) ++failures;
    bool threw = false;
    try {
        (void)r.at(99);
    } catch (std::out_of_range&) {
        threw = true;
    }
#if __cpp_exceptions
    if (!threw) ++failures;
#endif

    // comparisons and swap
    std::deque<int> x = {1, 2};
    std::deque<int> y = {1, 3};
    if (!(x < y) || x == y || !(y > x) || !(x <= y) || !(y >= x) || !(x != y)) ++failures;
    std::deque<int> s1 = {1, 2, 3};
    std::deque<int> s2 = {7};
    s1.swap(s2);
    if (s1.size() != 1 || s1[0] != 7 || s2.size() != 3 || s2[2] != 3) ++failures;
    swap(s1, s2);
    if (s1.size() != 3 || s2.size() != 1) ++failures;

    // move-only elements
    std::deque<std::unique_ptr<int> > ud;
    ud.push_back(std::make_unique<int>(1));
    ud.emplace_back(std::make_unique<int>(2));
    ud.push_front(std::make_unique<int>(0));
    if (ud.size() != 3 || *ud[0] != 0 || *ud[2] != 2) ++failures;

    std::printf("deque_basic=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
