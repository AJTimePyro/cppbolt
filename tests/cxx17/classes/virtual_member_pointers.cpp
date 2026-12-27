#include <cstdio>

struct V {
    int v;
    int getv() { return v; }
    virtual int virt() { return v + 1; }
};

struct B1 : virtual V {
    int b1;
};

struct B2 : virtual V {
    int b2;
};

struct D : B1, B2 {
    int d;
};

struct NV {
    int v;
    int getv() { return v; }
};

struct Mid : NV {
    int pad;
    int m;
};

int main() {
    D obj;
    obj.v = 42;
    obj.b1 = 1;
    obj.b2 = 2;
    obj.d = 3;
    B1* p1 = &obj;
    int V::* pd = &V::v;
    int (V::*pf)() = &V::getv;
    int (V::*pv)() = &V::virt;
    Mid mid;
    mid.NV::v = 7;
    mid.pad = 9;
    int NV::* pnv = &Mid::v;
    int (NV::*pnf)() = &Mid::getv;

    std::printf("%d %d %d %d %d %d %d %d\n",
        obj.*pd,
        p1->*pd,
        (obj.*pf)(),
        (p1->*pf)(),
        (obj.*pv)(),
        (p1->*pv)(),
        mid.*pnv,
        (mid.*pnf)());
    return 0;
}
