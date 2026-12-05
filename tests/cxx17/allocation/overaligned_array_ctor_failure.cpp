#include <cstdio>
static int ctors;
static int dtors;
static int throw_at;
static int caught;
static int order[16];

struct alignas(64) T {
    int v;
    T() : v(ctors) {
        if (ctors == throw_at) throw 42;
        order[ctors] = ctors;
        ++ctors;
    }
    ~T() { order[16 - dtors] = -v; ++dtors; }
};

static void test(int at, int n) {
    ctors = 0; dtors = 0; throw_at = at; caught = 0;
    try {
        T* p = new T[n];
        (void)p;
        std::printf("at=%d NO_THROW\n", at);
    } catch (int x) {
        caught = x;
    }
    int ok = 1;
    for (int i = 0; i < ctors; ++i) if (order[i] != i) ok = 0;
    for (int i = 0; i < dtors; ++i) if (order[16 - i] != -(ctors - 1 - i)) ok = 0;
    std::printf("at=%d n=%d caught=%d ctors=%d dtors=%d ok=%d\n", at, n, caught, ctors, dtors, ok);
}

int main() {
    test(0, 4);
    test(1, 4);
    test(3, 4);
    test(-1, 4);
    return 0;
}
