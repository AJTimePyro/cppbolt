#include <cstdio>
#include <deque>
#include <queue>
#include "../vector/fancy_allocator.h"

int main() {
    int failures = 0;

    std::queue<int, std::deque<int, FancyAlloc<int> > > q(FancyAlloc<int>(5));
    q.push(10);
    q.push(20);
    q.pop();
    if (q.front() != 20 || q.size() != 1) ++failures;

    std::printf("queue_fancy_ptr=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
