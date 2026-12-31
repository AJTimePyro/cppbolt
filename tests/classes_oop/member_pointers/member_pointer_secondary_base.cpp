#include <cstdio>

struct B {
    virtual ~B() {}
    virtual int vf() { return tag; }
    virtual B* clone() { return this; }
    int tag;
    B() : tag(7) {}
};
struct Mid : virtual B {
    virtual int onlymid() { return mid_v; }
    Mid* clone() override { return this; }
    int mid_v;
    Mid() : mid_v(0) {}
};
struct Other : virtual B {
    virtual int onlyother() { return other_v; }
    int other_v;
    Other() : other_v(0) {}
};
struct Leaf : Mid, Other {
    int leaf_v;
    Leaf() : leaf_v(0) {}
};
struct LeafR : Other, Mid {
    int leaf_v;
    LeafR() : leaf_v(0) {}
};
struct Top : Leaf {
    virtual int onlytop() { return leaf_v; }
};
struct TopR : LeafR {
    int onlymid() override { return 1000 + mid_v; }
    int onlyother() override { return 2000 + other_v; }
};
struct Mid2 : virtual B {
    virtual int only2() { return mid2_v; }
    int mid2_v;
    Mid2() : mid2_v(0) {}
};
struct Deep : Other, Mid2 {
    int deep_v;
    Deep() : deep_v(0) {}
};

// Non-virtual secondary base control.
struct NV1 {
    virtual ~NV1() {}
    virtual int f() { return nv1_v; }
    int nv1_v;
    NV1() : nv1_v(0) {}
};
struct NV2 {
    virtual ~NV2() {}
    virtual int g() { return nv2_v; }
    int nv2_v;
    NV2() : nv2_v(0) {}
};
struct NVBoth : NV1, NV2 {};

template <class T>
static void init(T& x) {
    x.tag = 70;
    x.mid_v = 101;
    x.other_v = 202;
    x.leaf_v = 303;
}

int main() {
    Leaf leaf;
    init(leaf);
    LeafR leafr;
    init(leafr);
    Top top;
    init(top);
    TopR topr;
    init(topr);
    Deep deep;
    deep.tag = 70;
    deep.other_v = 202;
    deep.mid2_v = 505;
    deep.deep_v = 606;

    // Direct calls on complete objects.
    std::printf("leaf=%d %d %d\n", leaf.onlymid(), leaf.onlyother(), leaf.vf());
    std::printf("leafr=%d %d %d\n", leafr.onlymid(), leafr.onlyother(), leafr.vf());
    std::printf("top=%d %d %d %d\n", top.onlymid(), top.onlyother(), top.vf(), top.onlytop());
    std::printf("topr=%d %d %d\n", topr.onlymid(), topr.onlyother(), topr.vf());
    std::printf("deep=%d %d %d\n", deep.only2(), deep.onlyother(), deep.vf());

    // Through base references.
    Mid& ml = leaf;
    std::printf("leaf_as_mid=%d\n", ml.onlymid());
    Mid& mlr = leafr;
    std::printf("leafr_as_mid=%d\n", mlr.onlymid());
    Other& ol = leaf;
    std::printf("leaf_as_other=%d\n", ol.onlyother());
    Other& olr = leafr;
    std::printf("leafr_as_other=%d\n", olr.onlyother());
    B& bl = leaf;
    B& blr = leafr;
    std::printf("as_b=%d %d\n", bl.vf(), blr.vf());
    Mid& mt = top;
    Mid& mtr = topr;
    std::printf("top_as_mid=%d topr_as_mid=%d\n", mt.onlymid(), mtr.onlymid());
    LeafR& ltr = topr;
    std::printf("topr_as_leafr=%d %d\n", ltr.onlymid(), ltr.onlyother());
    Leaf& lt = top;
    std::printf("top_as_leaf=%d %d\n", lt.onlymid(), lt.onlyother());
    Mid2& md = deep;
    std::printf("deep_as_mid2=%d\n", md.only2());

    // Through base pointers.
    Mid* pl = &leaf;
    Mid* plr = &leafr;
    std::printf("ptr_mid=%d %d\n", pl->onlymid(), plr->onlymid());
    Other* po = &leaf;
    Other* por = &leafr;
    std::printf("ptr_other=%d %d\n", po->onlyother(), por->onlyother());
    B* pb = &leafr;
    std::printf("ptr_b_vf=%d\n", pb->vf());
    Mid2* pd = &deep;
    std::printf("ptr_deep2=%d\n", pd->only2());

    // PMFs formed on the complete class.
    int (LeafR::*pm_lr_mid)() = &LeafR::onlymid;
    std::printf("pmf_leafr_mid=%d\n", (leafr.*pm_lr_mid)());
    int (LeafR::*pm_lr_other)() = &LeafR::onlyother;
    std::printf("pmf_leafr_other=%d\n", (leafr.*pm_lr_other)());
    int (Leaf::*pm_l_mid)() = &Leaf::onlymid;
    std::printf("pmf_leaf_mid=%d\n", (leaf.*pm_l_mid)());
    int (Deep::*pm_deep2)() = &Deep::only2;
    std::printf("pmf_deep2=%d\n", (deep.*pm_deep2)());
    int (TopR::*pm_tr_mid)() = &TopR::onlymid;
    std::printf("pmf_topr_mid=%d\n", (topr.*pm_tr_mid)());

    // PMFs formed on the base, applied to derived objects.
    int (Mid::*pm_mid)() = &Mid::onlymid;
    std::printf("pmf_mid_on_leaf=%d\n", (leaf.*pm_mid)());
    std::printf("pmf_mid_on_leafr=%d\n", (leafr.*pm_mid)());
    std::printf("pmf_mid_on_topr=%d\n", (topr.*pm_mid)());
    int (Other::*pm_other)() = &Other::onlyother;
    std::printf("pmf_other_on_leaf=%d\n", (leaf.*pm_other)());
    std::printf("pmf_other_on_leafr=%d\n", (leafr.*pm_other)());
    int (B::*pm_b)() = &B::vf;
    std::printf("pmf_b_on_leafr=%d\n", (leafr.*pm_b)());
    int (Mid2::*pm_m2)() = &Mid2::only2;
    std::printf("pmf_mid2_on_deep=%d\n", (deep.*pm_m2)());

    // Converted PMFs.
    int (LeafR::*pm_conv1)() = pm_mid;
    std::printf("pmf_conv_mid_leafr=%d\n", (leafr.*pm_conv1)());
    int (Leaf::*pm_conv2)() = pm_other;
    std::printf("pmf_conv_other_leaf=%d\n", (leaf.*pm_conv2)());
    int (TopR::*pm_conv3)() = pm_mid;
    std::printf("pmf_conv_mid_topr=%d\n", (topr.*pm_conv3)());
    // PMF equality is route-invariant in cppbolt by design.
    int (Mid::*pm_a)() = &Mid::onlymid;
    int (LeafR::*pm_b2)() = &LeafR::onlymid;
    int (LeafR::*pm_a_conv)() = pm_a;
    std::printf("eq_route=%d\n", (int)(pm_a_conv == pm_b2));

    // Covariant clone: direct through Mid&, and through a B PMF.
    Mid& mc = leafr;
    Mid* cloned_mid = mc.clone();
    std::printf("cov_direct_mid=%d\n", cloned_mid->mid_v);
    B* (B::*pm_clone)() = &B::clone;
    B* cloned_b = (leafr.*pm_clone)();
    std::printf("cov_pmf_tag=%d\n", cloned_b->tag);

    // Standalone controls (must not trap).
    Mid sm;
    sm.tag = 71;
    sm.mid_v = 111;
    std::printf("standalone_mid=%d %d %d\n", sm.onlymid(), sm.vf(), (sm.*pm_mid)());
    Other so;
    so.other_v = 222;
    std::printf("standalone_other=%d %d\n", so.onlyother(), (so.*pm_other)());

    // Non-virtual secondary control.
    NVBoth nv;
    nv.nv1_v = 11;
    nv.nv2_v = 22;
    int (NVBoth::*pm_nv2)() = &NVBoth::g;
    int (NV2::*pm_nv2b)() = &NV2::g;
    std::printf("nv=%d %d %d %d\n", nv.f(), nv.g(), (nv.*pm_nv2)(), (nv.*pm_nv2b)());

    return 0;
}
