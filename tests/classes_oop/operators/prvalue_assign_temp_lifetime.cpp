#include <cstdio>

// By-value operator=/operator+= results are prvalue temporaries: the
// destructor must run at the end of the full expression. The ref-returning
// forms are lvalues and must be untouched by that cleanup.
struct ByVal {
    int v;
    static int live;
    ByVal(int x = 0) : v(x) { ++live; }
    ByVal(const ByVal& o) : v(o.v) { ++live; }
    ~ByVal() { --live; }
    ByVal operator=(int x) { v = x; return ByVal(v); }
    ByVal operator+=(int n) { v += n; return ByVal(v); }
};
int ByVal::live = 0;

struct ByValParam {
    int v;
    static int live;
    ByValParam(int x = 0) : v(x) { ++live; }
    ByValParam(const ByValParam& o) : v(o.v) { ++live; }
    ~ByValParam() { --live; }
    ByValParam operator=(ByValParam o) { v = o.v; return ByValParam(v); }
};
int ByValParam::live = 0;

struct ByRef {
    int v;
    static int live;
    ByRef(int x = 0) : v(x) { ++live; }
    ByRef(const ByRef& o) : v(o.v) { ++live; }
    ~ByRef() { --live; }
    ByRef& operator=(const ByRef& o) { v = o.v; return *this; }
};
int ByRef::live = 0;

int main() {
    ByVal b(1);
    int x = (b = 7).v;
    int y = (b += 1).v;
    b = 9;
    b += 2;
    ByVal c(0);
    c = (b = 3);

    ByValParam p(1);
    ByValParam src(7);
    int px = (p = src).v;

    ByRef r(1);
    ByRef rsrc(4);
    int rv = (r = rsrc).v;

    std::printf("x=%d y=%d bv=%d cv=%d byval_live=%d\n", x, y, b.v, c.v, ByVal::live);
    std::printf("px=%d pv=%d byvalparam_live=%d\n", px, p.v, ByValParam::live);
    std::printf("rv=%d rvval=%d byref_live=%d\n", rv, r.v, ByRef::live);
    return 0;
}
