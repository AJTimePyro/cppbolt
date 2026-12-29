#include <cstdio>

struct Pad {
    char pad[16];
};
struct RetBase {
    int id;
};
// RetBase subobject sits at offset 16 inside RetDerived.
struct RetDerived : Pad, RetBase {
    int y;
};

struct B {
    virtual ~B() {}
    virtual RetBase* f() { return nullptr; }
};
struct D : B {
    RetDerived rd;
    int after[4];
    RetDerived* f() override { return &rd; }
};

int main() {
    D d;
    for (int i = 0; i < 16; ++i) d.rd.pad[i] = (char)i;
    d.rd.id = 111;
    d.rd.y = 222;
    for (int i = 0; i < 4; ++i) d.after[i] = 999;

    B* bp = &d;
    RetBase* via_b = bp->f();
    std::printf("via_b id=%d\n", via_b->id);

    // The stored vtable return adjustment converts to RetBase*; through
    // the derived static type it must be corrected back to RetDerived*.
    D* dp = &d;
    RetDerived* via_d = dp->f();
    std::printf("via_d id=%d y=%d\n", via_d->id, via_d->y);
    std::printf("same=%d\n", (int)(via_d == &d.rd));
    return 0;
}
