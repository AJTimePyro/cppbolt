#include <cstdio>
#include <cstdlib>
#include <cstddef>
#include <new>
static int nc = 0, dc = 0, sc = 0, ntc = 0;
void* operator new(std::size_t n, std::align_val_t a) { ++nc; (void)a; return malloc(n ? n : 1); }
void operator delete(void* p, std::align_val_t a) noexcept { ++dc; (void)a; free(p); }
void operator delete(void* p, std::size_t n, std::align_val_t a) noexcept { ++sc; (void)n; (void)a; free(p); }
void* operator new(std::size_t n, std::align_val_t a, const std::nothrow_t&) noexcept {
    ++ntc; (void)a; return malloc(n ? n : 1);
}
int main() {
    void* p = ::operator new(64, std::align_val_t(64));
    ::operator delete(p, std::align_val_t(64));
    void* q = ::operator new(64, std::align_val_t(32));
    ::operator delete(q, (std::size_t)64, std::align_val_t(32));
    void* r = ::operator new(64, std::align_val_t(16), std::nothrow);
    std::printf("calls=%d %d %d %d\n", nc, dc, sc, ntc);
    ::operator delete(r, std::align_val_t(16), std::nothrow);
}
