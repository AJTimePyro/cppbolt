#include <cstdio>
#include <new>

struct alignas(64) Big { int x; };

void handler() { std::printf("handler\n"); }

int main() {
    try { throw std::bad_alloc(); }
    catch (const std::bad_alloc& e) { std::printf("%s\n", e.what()); }
    try { throw std::bad_array_new_length(); }
    catch (const std::bad_alloc& e) { std::printf("%s\n", e.what()); }
    void* p = operator new(sizeof(Big), static_cast<std::align_val_t>(64));
    std::printf("aligned=%d\n", (int)(((size_t)p % 64) == 0));
    operator delete(p, static_cast<std::align_val_t>(64));
    std::new_handler old = std::set_new_handler(handler);
    std::printf("handler=%d\n", std::get_new_handler() == handler ? 1 : 0);
    std::set_new_handler(old);
    int x = 5;
    std::printf("launder=%d\n", *std::launder(&x));
}
