#include <cstdio>
#include <new>
int main() {
    void* p = ::operator new(8, std::nothrow);
    int* q = new (std::nothrow) int(7);
    int value = q ? *q : -1;
    ::operator delete(p, std::nothrow);
    ::operator delete(q, std::nothrow);
    std::printf("p=%d v=%d\n", p != 0, value);
}
