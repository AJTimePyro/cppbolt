#include <cstdio>
#include <utility>

// static_cast to a class type is direct-initialization: an xvalue operand
// selects the move constructor, and only a prvalue of the same class elides.
struct A {
    int v;
    A(int x) : v(x) {}
    A(const A& o) : v(o.v) {}
    A(A&& o) : v(o.v) {
        o.v = -1;
        std::printf("move\n");
    }
};

struct M {
    int v;
    M(int x) : v(x) {}
    M(const M&) = delete;
    M(M&& o) : v(o.v) {
        o.v = -1;
        std::printf("move M\n");
    }
};

A&& forward_rref(A&& a) { return static_cast<A&&>(a); }

int main() {
    A a{1};
    A b = static_cast<A>(std::move(a));
    std::printf("b=%d a=%d\n", b.v, a.v);

    M m{2};
    M n = static_cast<M>(std::move(m));
    std::printf("n=%d m=%d\n", n.v, m.v);

    A c{3};
    A d = static_cast<A>(forward_rref(std::move(c)));
    std::printf("d=%d c=%d\n", d.v, c.v);

    A e{4};
    A f = static_cast<A>(e);
    std::printf("f=%d e=%d\n", f.v, e.v);
    return 0;
}
