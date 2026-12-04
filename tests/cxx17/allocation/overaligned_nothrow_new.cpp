#include <cstdio>
#include <new>
static int dc = 0;
void operator delete(void* p, std::align_val_t a, const std::nothrow_t&) noexcept {
    ++dc; (void)a; ::operator delete(p);
}
struct alignas(64) W { int v; W() : v(5) {} };
struct alignas(64) Thrower { Thrower() { throw 7; } };
int main() {
    W* w = new (std::nothrow) W();
    std::printf("v=%d a=%d\n", w->v, ((unsigned long)w % 64) == 0);
    ::operator delete(w, std::align_val_t(64), std::nothrow);
    int caught = 0;
    try { Thrower* t = new (std::nothrow) Thrower(); (void)t; }
    catch (int x) { caught = x; }
    std::printf("caught=%d dc=%d\n", caught, dc);
}
