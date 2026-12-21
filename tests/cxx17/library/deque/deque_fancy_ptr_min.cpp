#include <cstdio>
#include <deque>
#include "../vector/fancy_allocator.h"

struct PairVal {
    int a;
    int b;
    PairVal(int x = 0, int y = 0) : a(x), b(y) {}
};

int main() {
    std::deque<PairVal, FancyAlloc<PairVal> > d(FancyAlloc<PairVal>(3));
    d.emplace_back(11, 22);
    std::deque<PairVal, FancyAlloc<PairVal> >::const_iterator cit = d.cbegin();
    std::printf("dq_min=%d\n", cit->a + cit->b);
    return 0;
}
