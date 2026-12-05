#include <cstdio>

struct Payload { int v; };

struct Value {
    friend int operator+(Value&, int) { return 1; }
    friend int operator+(const Value&, int) { return 2; }
    friend int operator+(Value&&, int) { return 3; }
};

struct ClassValue {
    friend Payload operator+(ClassValue&, int) { return Payload{1}; }
    friend Payload operator+(const ClassValue&, int) { return Payload{2}; }
    friend Payload operator+(ClassValue&&, int) { return Payload{3}; }
};

template <class T>
struct Boxed {
    friend int operator+(Boxed&, int) { return 1; }
    friend int operator+(const Boxed&, int) { return 2; }
    friend int operator+(Boxed&&, int) { return 3; }
};


struct IterLike {
    int* p;
    friend int operator+(IterLike& it, int) { return *it.p + 1; }
    friend int operator+(const IterLike& it, int) { return *it.p + 2; }
    friend int operator+(IterLike&& it, int) { return *it.p + 3; }
};

int main() {
    Value a;
    const Value b{};
    std::printf("rank=%d %d %d\n", a + 1, b + 1, Value{} + 1);
    std::printf("explicit=%d %d %d\n", operator+(a, 1), operator+(b, 1), operator+(Value{}, 1));

    ClassValue c;
    const ClassValue d{};
    Payload x = c + 1, y = d + 1, z = ClassValue{} + 1;
    std::printf("class=%d %d %d\n", x.v, y.v, z.v);

    Boxed<int> e;
    const Boxed<int> f{};
    std::printf("tmpl=%d %d %d\n", e + 1, f + 1, Boxed<int>{} + 1);

    int data = 10;
    IterLike g{&data};
    const IterLike h{&data};
    std::printf("iter=%d %d %d\n", g + 1, h + 1, IterLike{&data} + 1);
    return 0;
}
