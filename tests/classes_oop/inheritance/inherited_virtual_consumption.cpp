#include <cstdio>
#include <string>

struct S {
    int x;
};

struct B {
    virtual ~B() {}
    virtual int vf() { return tag; }
    virtual B* clone() { return this; }
    int tag;
    B() : tag(70) {}
};
struct Other : virtual B {
    virtual int onlyother() { return other_v; }
    int other_v;
    Other() : other_v(0) {}
};
struct Mid : virtual B {
    virtual int onlymid() { return mid_v; }
    virtual S smid() { return S{111}; }
    virtual std::string sname() { return "mid"; }
    Mid* clone() override { return this; }
    int mid_v;
    Mid() : mid_v(0) {}
};
struct Leaf : Mid, Other {};
struct LeafR : Other, Mid {
    int vf() override { return 114; }
    int onlymid() override { return 113; }
    S smid() override { return S{113}; }
    std::string sname() override { return "leafr"; }
    Mid* clone() override { return this; }
};
struct TopR : LeafR {
    int onlymid() override { return 115; }
};

static int sink_sum = 0;
static void sink(int v) { sink_sum += v; }
static int fwd_mid(Mid& r) { return r.onlymid(); }
static LeafR make_leafr() { return LeafR(); }

int main() {
    LeafR leafr;
    leafr.tag = 70;
    leafr.mid_v = 101;
    leafr.other_v = 202;
    Leaf leaf;
    leaf.tag = 71;
    leaf.mid_v = 102;
    leaf.other_v = 203;

    Mid& mlr = leafr;
    Mid& ml = leaf;
    Other& olr = leafr;

    // Direct dispatch through the secondary base, every consumption shape.
    int assigned = mlr.onlymid();
    printf("assign=%d\n", assigned);
    printf("inline=%d\n", mlr.onlymid());
    sink(mlr.onlymid());
    printf("nested=%d\n", sink_sum);
    sink_sum = 0;
    printf("binary=%d\n", mlr.onlymid() + 1);
    printf("cond=%d\n", mlr.onlymid() == 113 ? 1 : 0);
    printf("retfwd=%d\n", fwd_mid(mlr));
    printf("three=%d %d %d\n", mlr.onlymid(), mlr.vf(), olr.onlyother());
    printf("primary=%d %d\n", ml.onlymid(), ml.vf());

    // Temporary receivers.
    printf("temp=%d\n", make_leafr().onlymid());
    printf("temp2=%d\n", LeafR().onlymid());

    // Covariant clone through the secondary base, inline and assigned.
    printf("cov_inline=%d\n", mlr.clone()->mid_v);
    Mid* cloned = mlr.clone();
    printf("cov_assign=%d\n", cloned->mid_v);

    // Struct- and string-returning virtuals through the secondary base.
    S s_inline = mlr.smid();
    printf("struct_assign=%d\n", s_inline.x);
    printf("struct_inline=%d\n", mlr.smid().x);
    std::string name_assign = mlr.sname();
    printf("string_assign=%s\n", name_assign.c_str());
    printf("string_inline=%s\n", mlr.sname().c_str());

    // Member-function pointers formed on the secondary base.
    int (Mid::*pm)() = &Mid::onlymid;
    int pm_assigned = (leafr.*pm)();
    printf("pmf_assign=%d\n", pm_assigned);
    sink((leafr.*pm)());
    printf("pmf_inline=%d\n", sink_sum);

    int (LeafR::*pm_conv)() = pm;
    sink((leafr.*pm_conv)());
    printf("pmf_conv_inline=%d\n", sink_sum);

    // Three-level hierarchy: secondary-base dispatch on TopR.
    TopR topr;
    topr.mid_v = 104;
    Mid& mtr = topr;
    int top_assigned = mtr.onlymid();
    printf("top_assign=%d inline=%d\n", top_assigned, mtr.onlymid());

    printf("done\n");
    return 0;
}
