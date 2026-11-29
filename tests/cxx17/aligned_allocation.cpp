#include <cstdio>
#include <new>
#include <memory>

template <int N> struct alignas(N) Aligned { char data[N]; };

enum class E : unsigned long { A = 64 };

int main() {
    Aligned<16>* a = new Aligned<16>();
    Aligned<32>* b = new Aligned<32>();
    Aligned<64>* c = new Aligned<64>();
    std::printf("new=%d %d %d\n",
        ((unsigned long)a % 16) == 0,
        ((unsigned long)b % 32) == 0,
        ((unsigned long)c % 64) == 0);
    delete a; delete b; delete c;

    std::allocator<Aligned<64>> al;
    Aligned<64>* p = al.allocate(2);
    std::printf("alloc=%d\n", ((unsigned long)p % 64) == 0);
    al.deallocate(p, 2);

    E e = E(64);
    std::printf("enum=%d\n", (int)e == 64);
}
