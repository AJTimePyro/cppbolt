#include <cstdio>
#include <cstdlib>
#include <cstddef>
#include <new>
static int nc = 0, dc = 0;
void* operator new[](std::size_t n) { ++nc; return malloc(n ? n : 1); }
void operator delete[](void* p) noexcept { ++dc; free(p); }
int main() {
    void* p = ::operator new[](8);
    ::operator delete[](p);
    std::printf("calls=%d %d\n", nc, dc);
}
