#include <cstdio>

struct Iter {
    int v;
    Iter operator-(int n) const { return Iter{v - n}; }
    int operator-(const Iter& o) const { return v - o.v; }
};

struct Proxy {
    int v;
    operator int() const { return v; }
};

int main() {
    Iter a{10}, b{3};
    int d = b - a;
    Iter shifted = b - 2;
    std::printf("sel=%d%d\n", d, shifted.v);
    bool one = true;
    Proxy zero{0};
    std::printf("cmp=%d%d\n", (int)(one < zero), (int)(zero < one));
    return 0;
}
