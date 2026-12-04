#include <cstdio>
#include <new>
struct S { int v; S():v(1){} ~S(){} };
void* operator new[](size_t, const std::nothrow_t&) noexcept { return 0; }
void operator delete[](void*, const std::nothrow_t&) noexcept {}
int main() {
    int canary = 0x5a5a5a5a;
    S* p = new(std::nothrow) S[3];
    std::printf("%d %d\n", p==0, canary==0x5a5a5a5a);
    return 0;
}
