#include <cstdio>
#include <cstdlib>
#include <cstddef>
#include <new>
static int sd = 0, sda = 0;
void operator delete(void* p, std::size_t n) noexcept { ++sd; (void)n; free(p); }
void operator delete[](void* p, std::size_t n) noexcept { ++sda; (void)n; free(p); }
int main() {
    void* p = malloc(8);
    ::operator delete(p, 8u);
    void* q = malloc(16);
    ::operator delete[](q, 16u);
    std::printf("calls=%d %d\n", sd, sda);
}
