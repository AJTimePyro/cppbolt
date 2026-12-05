#include <cstdio>

struct S {
    int value;
    constexpr S(int n) : value(n) {}
    constexpr void set(int n) { value = n; }
    constexpr void add(int n) { value += n; }
    constexpr int get() const { return value; }
};

constexpr int mutate() {
    S s(1);
    s.set(5);
    s.add(2);
    return s.get();
}

constexpr void bump(S s) { s.set(99); }
constexpr int by_value() {
    S s(1);
    bump(s);
    return s.get();
}

constexpr void set_ref(S& s, int n) { s.set(n); }
constexpr int by_reference() {
    S s(1);
    set_ref(s, 8);
    return s.get();
}

constexpr int by_pointer() {
    S s(1);
    S* p = &s;
    p->set(6);
    return s.get();
}

struct Counter {
    int n;
    constexpr Counter(int v) : n(v) {}
    constexpr int down(int k) {
        if (k == 0) return n;
        n -= 1;
        return down(k - 1);
    }
};
constexpr int recurse() {
    Counter c(5);
    return c.down(3);
}

struct Base {
    int b;
    constexpr Base(int v) : b(v) {}
    constexpr void set_b(int v) { b = v; }
};
struct Derived : Base {
    int d;
    constexpr Derived(int v) : Base(v), d(v + 1) {}
    constexpr void set_d(int v) { d = v; }
    constexpr int sum() const { return b + d; }
};
constexpr int base_subobject() {
    Derived x(1);
    x.set_b(10);
    x.set_d(20);
    return x.sum();
}

struct Inherited : Base {
    constexpr Inherited(int v) : Base(v) {}
    constexpr int bump() {
        set_b(b + 1);
        return b;
    }
};
constexpr int inherited_call() {
    Inherited x(1);
    return x.bump();
}

struct Arr {
    int a[3];
    constexpr Arr(int x, int y, int z) : a{x, y, z} {}
    constexpr void set(int i, int v) { a[i] = v; }
    constexpr int get(int i) const { return a[i]; }
};
constexpr int array_member() {
    Arr a(1, 2, 3);
    a.set(1, 9);
    return a.get(1);
}

static_assert(mutate() == 7, "member mutation");
static_assert(by_value() == 1, "value parameter is an independent copy");
static_assert(by_reference() == 8, "reference parameter aliases the object");
static_assert(by_pointer() == 6, "pointer member call aliases the object");
static_assert(recurse() == 2, "recursive member call");
static_assert(base_subobject() == 30, "base subobject mutation");
static_assert(inherited_call() == 2, "unqualified inherited member call");
static_assert(array_member() == 9, "array member mutation");

constexpr int* change(int& first, int& second) {
    ++first;
    ++second;
    return &first;
}

constexpr int aliased_field() {
    S s(1);
    int* p = change(s.value, s.value);
    return *p + s.value;
}
static_assert(aliased_field() == 6, "reference effects through an aliased field");

int main() {
    std::printf("%d %d %d %d %d %d %d %d\n", mutate(), by_value(), by_reference(),
                by_pointer(), recurse(), base_subobject(), array_member(), inherited_call());
}
