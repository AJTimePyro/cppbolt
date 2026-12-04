#include <cstdio>
#include <cstdlib>
#include <new>
struct alignas(64) Aligned {
    static void* operator new(std::size_t n, std::align_val_t a) {
        std::printf("class aligned new\n");
        return ::operator new(n, a);
    }
    static void operator delete(void* p, std::align_val_t a) {
        std::printf("class aligned delete\n");
        ::operator delete(p, a);
    }
};
struct Element {
    int value;
    ~Element() { std::printf("destroy %d\n", value); }
    static void operator delete[](void* p) {
        std::printf("class delete[]\n");
        std::free(p);
    }
};
void* operator new[](std::size_t n) { return std::malloc(n); }
void operator delete[](void* p) noexcept {
    std::printf("global delete[]\n");
    std::free(p);
}
int main() {
    Aligned* a = new Aligned;
    delete a;
    Element* e = ::new Element[2];
    e[0].value = 1;
    e[1].value = 2;
    ::delete[] e;
}
