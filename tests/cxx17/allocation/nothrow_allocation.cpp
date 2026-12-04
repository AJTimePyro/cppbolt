#include <cstdio>
#include <new>
int main() {
    void* p = ::operator new(8, std::nothrow);
    int* q = new (std::nothrow) int(7);
    int* another = new (std::nothrow) int(9);
    if (!q || !another || q == another || *another != 9) return 1;
    int value = *q;
    delete another;
    ::operator delete(p, std::nothrow);
    ::operator delete(q, std::nothrow);
    std::printf("p=%d v=%d\n", p != 0, value);
}
