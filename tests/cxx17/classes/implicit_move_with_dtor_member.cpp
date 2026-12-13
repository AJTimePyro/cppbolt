#include <cstdio>
#include <memory>

struct R {
    int v;
    R() : v(0) {}
    R(int x) : v(x) {}
    R(const R& o) : v(o.v + 100) {}
    R(R&& o) : v(o.v + 200) { o.v = 0; }
};

struct Impl {
    R r;
    Impl() : r(1) {}
    ~Impl() {}
    Impl(Impl&& o) : r(static_cast<R&&>(o.r)) {}
};

// A synthesized destructor (from the Impl member) must not suppress the
// implicit move constructor.
struct W {
    Impl t;
    W() : t() {}
};

// A user-declared destructor does suppress it, even when defaulted.
struct W2 {
    R r;
    ~W2() = default;
};

struct P {
    std::unique_ptr<int> p;
    P() : p(new int(7)) {}
};

int main() {
    W a;
    W b(static_cast<W&&>(a));
    W2 c;
    W2 d(static_cast<W2&&>(c));
    P x;
    P y(static_cast<P&&>(x));
    std::printf("%d %d %d %d\n", b.t.r.v, d.r.v, x.p.get() == nullptr,
                y.p.get() != nullptr);
    return 0;
}
