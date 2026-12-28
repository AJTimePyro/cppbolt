#include <cstdio>
struct V { int v = 1; virtual ~V() {} };
struct D : V { int d = 2; };
struct VB { int vb = 5; virtual ~VB() {} };
struct Mid : virtual VB { int m = 1; };
struct Leaf : Mid { int l = 2; };
struct L { virtual int lf() { return 1; } virtual ~L() {} };
struct R { virtual int rf() { return 2; } virtual ~R() {} };
struct Both : L, R { int lf() override { return 3; } int rf() override { return 4; } };
int main(){
    D d; V* pv = &d;
    printf("down=%d ", dynamic_cast<D*>(pv) ? dynamic_cast<D*>(pv)->d : -1);
    V vobj; V* pv2 = &vobj;
    printf("fail=%d ", dynamic_cast<D*>(pv2) == nullptr);
    printf("void=%d ", (int)((long long)dynamic_cast<void*>(pv) - (long long)(void*)&d == 0));
    Leaf leaf; VB* pvb = &leaf;
    Mid* pm = dynamic_cast<Mid*>(pvb);
    printf("vb_down=%d ", pm ? pm->m : -1);
    Both both; L* pl = &both;
    R* pr = dynamic_cast<R*>(pl);
    printf("cross=%d ", pr ? pr->rf() : -1);
    V* pnull = nullptr;
    printf("null=%d\n", dynamic_cast<D*>(pnull) == nullptr);
    return 0;
}
