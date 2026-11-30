#include <cstdio>
static int ctors;
static int dtors;
static int order[32];
static int strides_ok;

struct alignas(16) A16 { int v; A16() : v(0) { order[ctors++] = -1; } ~A16() { order[dtors++] = -v; } };
struct alignas(32) A32 { int v; A32() : v(0) { order[ctors++] = -1; } ~A32() { order[dtors++] = -v; } };
struct alignas(64) A64 { int v; A64() : v(0) { order[ctors++] = -1; } ~A64() { order[dtors++] = -v; } };
struct alignas(128) A128 { int v; A128() : v(0) { order[ctors++] = -1; } ~A128() { order[dtors++] = -v; } };

template <typename T>
static void run(const char* name, int n, unsigned long align) {
    ctors = 0; dtors = 0; strides_ok = 1;
    T* p = new T[n];
    for (int i = 0; i < n; ++i) p[i].v = i + 1;
    for (int i = 0; i + 1 < n; ++i)
        if ((unsigned long)&p[i + 1] - (unsigned long)&p[i] != sizeof(T)) strides_ok = 0;
    std::printf("%s n=%d ctor=%d align=%d stride=%d", name, n, ctors,
                (((unsigned long)p % align) == 0), strides_ok);
    delete[] p;
    int order_ok = 1;
    for (int i = 0; i < n; ++i) if (order[i] != -(n - i)) order_ok = 0;
    std::printf(" dtor=%d order=%d\n", dtors, order_ok);
}

int main() {
    run<A16>("A16", 0, 16);
    run<A16>("A16", 1, 16);
    run<A32>("A32", 3, 32);
    run<A64>("A64", 4, 64);
    run<A128>("A128", 2, 128);
    for (int k = 0; k < 10; ++k) run<A64>("A64", 3, 64);
    return 0;
}
