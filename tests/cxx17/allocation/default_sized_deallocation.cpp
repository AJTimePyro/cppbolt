#include <cstdio>
#include <cstdlib>
#include <new>
int main() {
    void* p = ::operator new(8);
    ::operator delete(p, 8u);
    void* q = ::operator new[](16);
    ::operator delete[](q, 16u);
    std::printf("ok=1\n");
}
