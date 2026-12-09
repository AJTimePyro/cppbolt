#include <cstdio>
#include <deque>
#include <memory_resource>
#include <type_traits>

int main() {
    int failures = 0;

    // Integral arguments are not iterators.
    std::deque<int> fill(3, 5);
    if (fill.size() != 3 || fill[0] != 5) ++failures;
    int raw[] = {7, 8};
    std::deque<int> range(raw, raw + 2);
    if (range.size() != 2 || range[1] != 8) ++failures;

    // Both C++17 CTAD guides.
    std::allocator<int> alloc;
    std::deque deduced(raw, raw + 2);
    if (!std::is_same<decltype(deduced), std::deque<int, std::allocator<int> > >::value) ++failures;
    std::deque deduced_alloc(raw, raw + 2, alloc);
    if (!std::is_same<decltype(deduced_alloc), std::deque<int, std::allocator<int> > >::value) ++failures;

    // std::pmr::deque uses the polymorphic allocator.
    std::pmr::deque<int> pd;
    for (int i = 0; i < 100; ++i) pd.push_back(i);
    if (pd.size() != 100 || pd[50] != 50) ++failures;
    pd.push_front(-1);
    if (pd.front() != -1) ++failures;

    std::printf("deque_ctad_pmr=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
