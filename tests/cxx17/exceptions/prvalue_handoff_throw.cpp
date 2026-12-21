#include <cstdio>

struct S {
    int v;
    S(int x) : v(x) { std::printf("+%d ", v); }
    S(const S& o) : v(o.v + 10) { std::printf("c%d ", v); }
    ~S() { std::printf("-%d ", v); }
};

S make(S s) {
    std::printf("m(%d) ", s.v);
    return S(s.v + 8);
}

int main() {
    try {
        throw make(S(1));
    } catch (S e) {
        std::printf("caught(%d) ", e.v);
    }
    std::printf("end\n");
    return 0;
}
