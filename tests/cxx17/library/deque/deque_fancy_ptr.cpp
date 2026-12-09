#include <cstdio>
#include <deque>
#include "../vector/fancy_allocator.h"

struct PairVal {
    int a;
    int b;
    PairVal(int x = 0, int y = 0) : a(x), b(y) {}
};

int main() {
    int failures = 0;

    FancyAlloc<int> alloc(7);
    std::deque<int, FancyAlloc<int> > d(alloc);
    for (int i = 0; i < 40; ++i) d.push_back(i);
    for (int i = 1; i <= 20; ++i) d.push_front(-i);
    if (d.size() != 60 || d.front() != -20 || d.back() != 39) ++failures;

    d.insert(d.begin() + 10, 5, 99);
    if (d.size() != 65 || d[10] != 99 || d[14] != 99) ++failures;

    d.erase(d.begin() + 10, d.begin() + 15);
    if (d.size() != 60) ++failures;

    d.resize(70, 42);
    if (d.size() != 70 || d.back() != 42) ++failures;
    d.shrink_to_fit();

    std::deque<int, FancyAlloc<int> > d2(d);
    if (d2 != d || d2.get_allocator().id != 7) ++failures;

    std::deque<int, FancyAlloc<int> > d3(FancyAlloc<int>(9));
    d3.push_back(1);
    d3.swap(d2);
    if (d3.size() != 70 || d2.size() != 1) ++failures;

    // Const iterator operator-> returns FancyPtr<const PairVal>.
    std::deque<PairVal, FancyAlloc<PairVal> > dp(FancyAlloc<PairVal>(3));
    dp.emplace_back(11, 22);
    std::deque<PairVal, FancyAlloc<PairVal> >::const_iterator cit = dp.cbegin();
    if (cit->a != 11 || cit->b != 22) ++failures;

    std::printf("deque_fancy_ptr=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
