#include <cstdio>

struct S {
    int v;
    S(int x = 0) : v(x) {}
    explicit operator bool() const { return v != 0; }
};

struct Wrap {
    typedef int type;
};

int gn;
struct Guard {
    int id;
    Guard(int i) : id(i) { std::printf("Guard(%d)\n", id); }
    ~Guard() { std::printf("~Guard(%d)\n", id); }
    explicit operator bool() const { return id != 0; }
};

int main() {
    if (int x = 5) std::printf("if %d\n", x);
    if (int x{6}) std::printf("brace %d\n", x);
    if (auto y = 7) std::printf("auto %d\n", y);
    if (S s{8}) std::printf("struct %d\n", s.v);
    if (Wrap::type w = 9) std::printf("qual %d\n", w);

    int tries = 0;
    if (tries) {
        std::printf("no\n");
    } else if (int z = 3) {
        std::printf("elseif %d\n", z);
    }

    switch (int t = 2) {
        case 1: std::printf("one\n"); break;
        case 2: std::printf("two %d\n", t); break;
        default: std::printf("def\n"); break;
    }

    int n = 0, sum = 0;
    while (int x = ++n) {
        if (x > 4) break;
        sum += x;
    }
    std::printf("while n=%d sum=%d\n", n, sum);
    int x = 77;
    std::printf("x-after-while %d\n", x);

    int m = 0, hits = 0;
    while (int x = ++m) {
        if (x < 3) continue;
        if (x > 5) break;
        hits += x;
    }
    std::printf("cont m=%d hits=%d\n", m, hits);

    gn = 0;
    while (Guard g{++gn}) {
        std::printf("body %d\n", g.id);
        if (gn == 1) continue;
        if (gn == 2) break;
    }
    std::printf("after\n");

    if (int q = 1) std::printf("q1 %d\n", q);
    int q = 99;
    std::printf("q-after %d\n", q);
    return 0;
}
