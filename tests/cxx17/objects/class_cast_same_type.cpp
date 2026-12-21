#include <cstdio>

struct A {
    int v;
    A(int x) : v(x) {}
    A(const A& o) : v(o.v + 10) { std::printf("copy\n"); }
    A(A&& o) : v(o.v + 20) { std::printf("move\n"); }
};

struct Own {
    int* p;
    Own(int v) : p(new int(v)) {}
    Own(const Own& o) : p(new int(*o.p)) { std::printf("own copy\n"); }
    ~Own() { delete p; }
};

int main() {
    A a(1);
    A b = (A)a;
    A c = static_cast<A>(a);
    std::printf("%d %d %d\n", a.v, b.v, c.v);
    A d = static_cast<A>(static_cast<A&&>(a));
    std::printf("%d\n", d.v);
    A e = static_cast<A>(A(9));
    std::printf("%d\n", e.v);
    const A f(2);
    A g = static_cast<A>(f);
    std::printf("%d\n", g.v);
    Own o(5);
    Own p = (Own)o;
    std::printf("%d %d\n", *o.p, *p.p);
    return 0;
}
