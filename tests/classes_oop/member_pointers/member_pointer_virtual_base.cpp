#include <cstdio>

struct VB {
    int vb = 5;
    virtual int vf() { return vb + 100; }
    virtual ~VB() {}
};
struct Mid : virtual VB {
    int m = 1;
    int vf() override { return m + 60; }
    virtual int onlymid() { return m + 70; }
    Mid() : m(7) {}
};
struct Other : virtual VB {
    int o = 3;
    int vf() override { return o + 30; }
};
struct Leaf : Mid, Other {
    int l = 2;
    int vf() override { return l + 80; }
};

int main() {
    Leaf leaf;
    std::printf("init m=%d l=%d vb=%d\n", leaf.m, leaf.l, leaf.vb);
    int VB::*pv = &VB::vb;
    std::printf("apply_vb=%d\n", leaf.*pv);
    int Mid::*pm = &Mid::m;
    std::printf("mid_on_leaf=%d\n", leaf.*pm);
    int Leaf::*pl = &Leaf::m;
    std::printf("leaf_named_mid=%d eq=%d\n", leaf.*pl, (int)(pl == pm));
    int (Mid::*pmf)() = &Mid::vf;
    std::printf("pmf_mid=%d\n", (leaf.*pmf)());
    int (Leaf::*plf)() = &Leaf::vf;
    std::printf("pmf_leaf=%d\n", (leaf.*plf)());
    int (Leaf::*plf2)() = pmf;
    std::printf("pmf_converted=%d\n", (leaf.*plf2)());
    int (Mid::*pmo)() = &Mid::onlymid;
    std::printf("pmf_onlymid=%d\n", (leaf.*pmo)());
    int (VB::*pvf)() = &VB::vf;
    std::printf("pmf_vb=%d\n", (leaf.*pvf)());
    Mid standalone;
    std::printf("standalone pmf=%d onlymid=%d\n", (standalone.*pmf)(), (standalone.*pmo)());
    return 0;
}
