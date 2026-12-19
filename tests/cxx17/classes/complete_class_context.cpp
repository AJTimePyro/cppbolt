#include <cstdio>

struct A {
    A() : from_typedef(sizeof(H2)), from_nested(sizeof(M)) {}
    void body() {
        H h = 1;
        N n;
        n.x = 2;
        S<int> s;
        s.v = 3;
        std::printf("%d %d %d %d\n", h, n.x, s.v, sizeof(H));
    }
    int default_argument(int v = N::value) { return v; }
    void noexcept_spec() noexcept(noexcept(N::value)) {}
    int field = N::value;
    friend int friend_body(A) {
        Later t;
        return t.x;
    }
    int from_typedef;
    int from_nested;
    typedef int H;
    typedef int H2;
    struct N {
        int x;
        static const int value = 7;
    };
    struct M {
        int a;
        int b;
    };
    struct Later {
        int x;
        Later() : x(3) {}
    };
    template <class T>
    struct S {
        T v;
    };
};

struct Outer {
    struct Inner {
        int f() {
            H h = 2;
            return h;
        }
        friend int nested_friend(Inner i) {
            H h = 3;
            return h + i.f();
        }
    };
    typedef int H;
};

template <class T>
struct TOuter {
    struct Inner {
        T v;
        friend T nested_template_friend(Inner i) {
            U u = 2;
            return i.v + u;
        }
    };
    typedef T U;
};

struct LateStatic {
    friend int late_static_friend(LateStatic&) { return t.n; }
    struct T { int n = 3; };
    static T t;
};
LateStatic::T LateStatic::t;

struct StaticFriend {
    friend int static_friend(StaticFriend&) { return k + g(); }
    friend int enum_friend(StaticFriend&) { return A; }
    enum E { A = 5 };
    static const int k = 4;
    static int g() { return 2; }
};

struct NestedStaticOwner {
    enum OuterEnum { OA = 6 };
    static int u;
    struct Inner {
        enum InnerEnum { IA = 5 };
        friend int nested_static_friend(Inner&) { return t + u + OA + IA; }
        static int t;
    };
};
int NestedStaticOwner::u = 4;
int NestedStaticOwner::Inner::t = 3;

int main() {
    A a;
    a.body();
    std::printf("%d %d\n", a.default_argument(), a.field);
    a.noexcept_spec();
    Outer::Inner inner;
    std::printf("%d\n", inner.f());
    std::printf("%d %d %d\n", a.from_typedef, a.from_nested, friend_body(a));
    std::printf("%d\n", nested_friend(inner));
    TOuter<int>::Inner tinner{3};
    std::printf("%d\n", nested_template_friend(tinner));
    LateStatic ls;
    std::printf("%d\n", late_static_friend(ls));
    StaticFriend sf;
    std::printf("%d %d\n", static_friend(sf), enum_friend(sf));
    NestedStaticOwner::Inner nsi;
    std::printf("%d\n", nested_static_friend(nsi));
    return 0;
}
