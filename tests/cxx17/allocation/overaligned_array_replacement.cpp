#include <cstdio>
#include <cstdlib>
#include <new>
static int nc = 0, dc = 0, sdc = 0;
static std::size_t last_size = 0, last_align = 0;
static void* last_new = nullptr;
static void* last_del = nullptr;
static void* aligned_malloc(std::size_t n, std::size_t a) {
    void* raw = malloc(n + a + sizeof(void*));
    if (!raw) return nullptr;
    unsigned long base = (unsigned long)raw + sizeof(void*) + a;
    unsigned long aligned = base - (base % a);
    *(void**)(aligned - sizeof(void*)) = raw;
    return (void*)aligned;
}
void* operator new[](std::size_t n, std::align_val_t a) {
    ++nc; last_size = n; last_align = (std::size_t)a;
    last_new = aligned_malloc(n ? n : 1, (std::size_t)a);
    return last_new;
}
void operator delete[](void* p, std::align_val_t a) noexcept {
    ++dc; last_del = p; (void)a;
    if (p) free(*(void**)((unsigned long)p - sizeof(void*)));
}
void operator delete[](void* p, std::size_t n, std::align_val_t a) noexcept {
    ++sdc; last_del = p; (void)n; (void)a;
    if (p) free(*(void**)((unsigned long)p - sizeof(void*)));
}
struct alignas(64) T { int v; T():v(7){} ~T(){} };
int main() {
    T* p = new T[3];
    int aligned = (((unsigned long)p % 64) == 0);
    int after_header = ((unsigned long)p - (unsigned long)last_new) == 64;
    delete[] p;
    std::printf("nc=%d dc=%d sdc=%d size=%lu align=%lu aligned=%d hdr=%d delmatch=%d\n",
                nc, dc, sdc, (unsigned long)last_size, (unsigned long)last_align,
                aligned, after_header, last_del == last_new);
    return 0;
}
