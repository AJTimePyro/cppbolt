#include <cstdio>
#include <new>
int main() {
    void* p = ::operator new(64, std::align_val_t(64));
    void* q = ::operator new[](64, std::align_val_t(64));
    void* r = ::operator new(64, std::align_val_t(32), std::nothrow);
    std::printf("p=%d q=%d r=%d\n",
        ((unsigned long)p % 64) == 0,
        ((unsigned long)q % 64) == 0,
        ((unsigned long)r % 32) == 0);
    ::operator delete(p, std::align_val_t(64));
    ::operator delete[](q, std::align_val_t(64));
    ::operator delete(r, std::align_val_t(32), std::nothrow);
}
