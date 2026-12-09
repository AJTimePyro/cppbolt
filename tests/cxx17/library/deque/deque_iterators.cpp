#include <cstdio>
#include <deque>
#include <memory>
#include <stdexcept>
#include <vector>

int main() {
    int failures = 0;
    int raw[] = {1, 2, 3, 4, 5};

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


    std::printf("deque_iterators=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
