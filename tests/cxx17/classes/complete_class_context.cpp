#include <cstdio>

struct A {
    void body() {
        H h = 1;
        N n;
        n.x = 2;
        S<int> s;
        s.v = 3;
        std::printf("%d %d %d %d\n", h, n.x, s.v, sizeof(H));
    }
    int default_argument(int v = N::value) { return v; }
    void noexcept_spec() noexcept(noexcept(N::value)) {}
    int field = N::value;
    typedef int H;
    struct N {
        int x;
        static const int value = 7;
    };
    template <class T>
    struct S {
        T v;
    };
};

struct Outer {
    struct Inner {
        int f() {
            H h = 2;
            return h;
        }
    };
    typedef int H;
};

int main() {
    A a;
    a.body();
    std::printf("%d %d\n", a.default_argument(), a.field);
    a.noexcept_spec();
    Outer::Inner inner;
    std::printf("%d\n", inner.f());
    return 0;
}
