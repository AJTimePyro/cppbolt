#include <cstdio>
#include <vector>

struct B {
    int x;
    B(int v) : x(v) { std::printf("B%d\n", v); }
};
struct DPlain : B {
    DPlain() : B(7) {}
};

struct L {
    operator int() const { return 9; }
};
struct DConv : B {
    DConv() : B(L()) {}
};

struct Agg {
    int a;
    int b;
};
struct DAgg : Agg {
    DAgg() : Agg{5, 6} {}
};

struct VecBase {
    std::vector<int> v;
    VecBase() : v{1, 2} {}
};
struct DVec : VecBase {
    DVec() : VecBase{} {}
};

struct CopyB {
    CopyB() { std::printf("defB\n"); }
    CopyB(const CopyB&) { std::printf("copyB\n"); }
};
struct DCopy : CopyB {
    DCopy(const CopyB& o) : CopyB(o) {}
};

template <class T>
struct TmplB {
    int x;
    TmplB(int v) : x(v) { std::printf("TB%d\n", v); }
};
struct DTmpl : TmplB<const char*> {
    DTmpl() : TmplB<const char*>(42) {}
};

struct MemTmplB {
    template <class U>
    MemTmplB(U) { std::printf("MBconv\n"); }
};
struct DMemTmpl : MemTmplB {
    DMemTmpl() : MemTmplB(L()) {}
};

int main() {
    DPlain a;
    DConv b;
    DAgg c;
    DVec d;
    CopyB cb;
    DCopy e(cb);
    DTmpl f;
    DMemTmpl g;
    std::printf("vals=%d %d %d %d %zu %d\n", a.x, b.x, c.a, c.b, d.v.size(), f.x);
    return 0;
}
