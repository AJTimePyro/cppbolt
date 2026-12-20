#include <cstdio>

// Non-trivial copy constructor with a trivial destructor: the parameter must
// still be copy-constructed into a caller-owned object.
struct A {
    A* p;
    A() : p(this) {}
    A(const A&) : p(this) {}
};

static int self_of(A a) {
    return a.p == &a;
}

struct Base {
    Base* p;
    Base() : p(this) {}
    Base(const Base&) : p(this) {}
};

struct Derived : Base {
    Derived() {}
    Derived(const Derived&) {}
};

static int base_self(Derived d) {
    return d.p == &d;
}

static bool same(const A* x, const A* y) {
    return x == y;
}

static int const_self(const A a) {
    return same(a.p, &a);
}

static int forwarded(A a) {
    return self_of(a);
}

static int recurse(A a, int n) {
    return n == 0 ? (a.p == &a) : recurse(a, n - 1);
}

static int with_default(A a, int k = 7) {
    return a.p == &a ? k : -k;
}

int main() {
    A a;
    A b(a);
    Derived d;
    Derived e(d);
    std::printf("%d %d %d\n", self_of(a), self_of(b), self_of(A()));
    std::printf("%d %d\n", const_self(a), const_self(A()));
    std::printf("%d %d\n", forwarded(a), recurse(a, 3));
    std::printf("%d %d\n", with_default(a), with_default(A(), 9));
    std::printf("%d %d\n", base_self(d), base_self(e));
    return 0;
}
