#include <cstdio>

struct Inner { int x, y; };
struct Payload {
    Inner in;
    int* ptr;
    int tag;
    Payload(int n, int* p, int t) : in{n, n + 1}, ptr(p), tag(t) {}
    Payload operator+(int n) const { return Payload(in.x + n, ptr, tag + n); }
    friend Payload operator+(int n, const Payload& p) { return p + n; }
};

template <class T>
struct Boxed {
    int v;
    Boxed(int x) : v(x) {}
    Boxed& operator+=(int n) { v += n; return *this; }
    Boxed operator+(int n) const { Boxed t = *this; t += n; return t; }
    friend Boxed operator+(int n, const Boxed& b) { return b + n; }
};

int main() {
    int marker = 42;
    Payload p(1, &marker, 7);
    Payload a = 3 + p;
    Payload b = operator+(3, p);
    Payload c = p + 3;
    std::printf("ops=%d %d %d %d %d\n", a.in.x, a.in.y, *a.ptr, a.tag, a.ptr == p.ptr);
    std::printf("forms=%d %d %d\n", a.in.x == b.in.x, b.in.x == c.in.x, c.in.x == 4);
    Boxed<int> bx(3);
    Boxed<int> res = 2 + bx;
    std::printf("tmpl=%d\n", res.v);
    return 0;
}
