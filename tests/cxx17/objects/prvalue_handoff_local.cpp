#include <cstdio>

struct S {
    int v;
    S(int x) : v(x) { std::printf("+%d ", v); }
    S(const S& o) : v(o.v + 10) { std::printf("c%d ", v); }
    ~S() { std::printf("-%d ", v); }
};

S f(S s) {
    std::printf("f(%d) ", s.v);
    return S(s.v + 20);
}

S wrap(S s) {
    std::printf("w(%d) ", s.v);
    return s;
}

int main() {
    S r = f(S(1));
    std::printf("r=%d ", r.v);
    S n = wrap(f(S(2)));
    std::printf("n=%d ", n.v);
    std::printf("end\n");
    return 0;
}
