// Valid templated mem-initializers (member, base, brace aggregate)
// construct normally at instantiation.
#include <cstdio>

struct B {
    B(int x) : x(x) {}
    int x;
};
struct Agg {
    int x;
    int y;
};

template <class T>
struct D {
    B b;
    Agg a;
    D() : b(3), a{4, 5} {}
};
template <class T>
struct Db : B {
    Db() : B(6) {}
};

int main() {
    D<int> d;
    Db<double> db;
    std::printf("%d %d %d %d\n", d.b.x, d.a.x, d.a.y, db.x);
    return 0;
}
