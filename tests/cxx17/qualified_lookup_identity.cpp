#include <cstdio>

int h(int v) { return v + 1; }
int h(int v, int w) { return v + w + 10; }
namespace ns { int h(int v) { return v + 200; } }
namespace outer { namespace inner { int f(int v) { return v + 7; } } }

struct Base { static int g(int v) { return v + 100; } };
struct Derived : Base {
    static int viaGlobal() { return ::h(2); }
    static int viaNamespace() { return ns::h(2); }
    static int two() { return ::h(2, 3); }
    static int nested() { return outer::inner::f(3); }
};

template <class T> T bump(T v) { return v + 1; }

int main() {
    std::printf("a=%d b=%d c=%d d=%d e=%d\n",
        Derived::viaGlobal(), Derived::viaNamespace(), Derived::two(),
        Derived::nested(), bump(2) + (int)bump(3.5) > 4 ? 1 : 0);
}
