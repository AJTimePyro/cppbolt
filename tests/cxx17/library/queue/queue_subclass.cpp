#include <cstdio>
#include <deque>
#include <queue>

using std::allocator;
using std::deque;

struct QueueSub : std::queue<int, deque<int, allocator<int> > > {
    int peek_front() { return this->c.front(); }
};

struct DefaultQueueSub : std::queue<int> {
    int peek_front() { return c.front(); }
};

int main() {
    int failures = 0;
    QueueSub qs;
    qs.push(7);
    if (qs.peek_front() != 7) ++failures;
    DefaultQueueSub dqs;
    dqs.push(8);
    if (dqs.peek_front() != 8) ++failures;
    std::printf("queue_subclass=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
