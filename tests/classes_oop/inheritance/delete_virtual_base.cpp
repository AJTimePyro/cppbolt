#include <cstdio>

static int dlog[16];
static int dn = 0;
static void reset_log() { dn = 0; }
static void show(const char* name) {
    std::printf("%s dn=%d:", name, dn);
    for (int i = 0; i < dn; ++i) std::printf(" %d", dlog[i]);
    std::printf("\n");
}

struct B {
    virtual ~B() { dlog[dn++] = 10; }
    virtual int vf() { return 0; }
    int tag;
    B() : tag(0) {}
};
struct Mid : virtual B {
    ~Mid() { dlog[dn++] = 1; }
    virtual int onlymid() { return 42; }
    int mid_v;
    Mid() : mid_v(0) {}
};
struct Other : virtual B {
    ~Other() { dlog[dn++] = 2; }
    virtual int onlyother() { return 44; }
    int other_v;
    Other() : other_v(0) {}
};
struct Leaf : Mid, Other {
    ~Leaf() { dlog[dn++] = 3; }
    int leaf_v;
    Leaf() : leaf_v(0) {}
};
struct LeafR : Other, Mid {
    ~LeafR() { dlog[dn++] = 4; }
    int leaf_v;
    LeafR() : leaf_v(0) {}
};

int main() {
    { Leaf* p = new Leaf; delete p; show("leaf_complete"); }
    reset_log();
    { Leaf* p = new Leaf; Mid* m = p; delete m; show("leaf_mid"); }
    reset_log();
    { Leaf* p = new Leaf; Other* o = p; delete o; show("leaf_other"); }
    reset_log();
    { Leaf* p = new Leaf; B* b = p; delete b; show("leaf_b"); }
    reset_log();
    { LeafR* p = new LeafR; delete p; show("leafr_complete"); }
    reset_log();
    { LeafR* p = new LeafR; Mid* m = p; delete m; show("leafr_mid"); }
    reset_log();
    { LeafR* p = new LeafR; Other* o = p; delete o; show("leafr_other"); }
    reset_log();
    { LeafR* p = new LeafR; B* b = p; delete b; show("leafr_b"); }
    return 0;
}
