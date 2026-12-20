#include <cstdio>
#include <cstdarg>

int v0(...) {
    return 7;
}

int v1(int n, ...) {
    return n;
}

int v2(int a, int b, ...) {
    return a * 10 + b;
}

int vd(int n, ...) {
    return n;
}

struct M {
    int total;
    int f(int n, ...) {
        va_list ap;
        va_start(ap, n);
        int s = 0;
        for (int i = 0; i < n; i++) s += va_arg(ap, int);
        va_end(ap);
        return s;
    }
};

struct S {
    int v;
    S(int x) : v(x) {}
    ~S() {}
};

int sfix(S s, ...) {
    va_list ap;
    va_start(ap, s);
    int extra = va_arg(ap, int);
    va_end(ap);
    return s.v * 10 + extra;
}

struct B {
    virtual int g(int n, ...) {
        va_list ap;
        va_start(ap, n);
        int s = 0;
        for (int i = 0; i < n; i++) s += va_arg(ap, int);
        va_end(ap);
        return s + 1000;
    }
};

struct D : B {
    int g(int n, ...) {
        va_list ap;
        va_start(ap, n);
        int s = 0;
        for (int i = 0; i < n; i++) s += va_arg(ap, int);
        va_end(ap);
        return s + 2000;
    }
};

int main() {
    M m;
    D d;
    B* b = &d;
    std::printf("%d\n", v0(1, 2, 3));
    std::printf("%d %d %d %d\n", v1(1), v1(1, 2), v1(7, 8, 9), v1(3, 4, 5, 6));
    std::printf("%d\n", v2(1, 2, 3));
    // A double extra must not corrupt the operand stack.
    std::printf("%d\n", vd(5, 2.5));
    std::printf("%d\n", m.f(3, 1, 2, 3));
    std::printf("%d\n", sfix(S(3), 4));
    std::printf("%d %d\n", b->g(2, 3, 4), d.g(2, 3, 4));
    return 0;
}
