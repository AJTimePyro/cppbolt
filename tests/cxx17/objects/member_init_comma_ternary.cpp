#include <cstdio>

struct K { int v; };
K make() { return K{1}; }

struct P {
    K first;
    P(const K& k) : first((make(), k)) {}
};

struct Q {
    K first;
    Q(bool c, const K& k) : first(c ? make() : k) {}
};

int main() {
    K* k = new K{9};
    { P p(*k); std::printf("%d\n", p.first.v); }
    { Q q(false, *k); std::printf("%d\n", q.first.v); }
    { Q q(true, *k); std::printf("%d\n", q.first.v); }
    std::printf("%d\n", k->v);
    delete k;
    int* big = new int[64];
    big[63] = 3;
    std::printf("%d\n", big[63]);
    delete[] big;
    return 0;
}
