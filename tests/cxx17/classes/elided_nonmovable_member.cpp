#include <cstdio>

struct N {
    int v;
    N(int x) : v(x) {}
    N(const N&) = delete;
    N(N&&) = delete;
};

N make(int x) { return N(x); }

struct P {
    N n;
    P(int x) : n(make(x)) {}
};

int main() {
    P p(7);
    std::printf("v=%d\n", p.n.v);
    return p.n.v == 7 ? 0 : 1;
}
