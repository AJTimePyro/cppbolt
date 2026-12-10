#include <cstdio>
#include <deque>
#include <queue>
#include <type_traits>

int main() {
    int failures = 0;

    // Allocator-extended constructors.
    std::allocator<int> qalloc;
    std::queue<int> qa1(qalloc);
    qa1.push(11);
    std::queue<int> qa2(qa1, qalloc);
    std::queue<int> qa3(std::deque<int>(2, 5), qalloc);
    std::deque<int> qsrc = {8, 9};
    std::queue<int> qa4(qsrc, qalloc);
    std::queue<int> qa5(std::move(qa1), qalloc);
    if (qa2.front() != 11 || qa3.size() != 2 || qa4.back() != 9 || qa5.front() != 11) ++failures;

    // Both C++17 CTAD guides.
    std::deque<int> dq = {1, 2, 3};
    std::queue q1(dq);
    if (!std::is_same<decltype(q1), std::queue<int, std::deque<int> > >::value) ++failures;
    std::queue q2(dq, std::allocator<int>());
    if (!std::is_same<decltype(q2), std::queue<int, std::deque<int> > >::value) ++failures;
    std::queue q3(q1, std::allocator<int>());
    if (!std::is_same<decltype(q3), std::queue<int, std::deque<int> > >::value) ++failures;
    std::queue q4(std::move(q1), std::allocator<int>());
    if (!std::is_same<decltype(q4), std::queue<int, std::deque<int> > >::value) ++failures;

    std::printf("queue_allocator_ctad=%d\n", failures == 0 ? 1 : 0);
    return failures;
}
