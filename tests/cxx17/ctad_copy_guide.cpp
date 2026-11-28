#include <cstdio>

template <class T>
struct Box {
    T value;
    explicit Box(T v) : value(v) {}
    Box(const Box& o) : value(o.value) {}
};

template <class T>
Box(T) -> Box<T>;

template <class T>
struct Identity;
template <>
struct Identity<Box<int> > {
    static const int value = 1;
};
template <>
struct Identity<Box<Box<int> > > {
    static const int value = 2;
};

int main() {
    Box b(7);
    Box c(b);
    Box d(static_cast<Box<int>&&>(b));
    std::printf("boxes=%d%d%d%d%d\n", c.value, d.value, Identity<decltype(c)>::value,
                Identity<decltype(d)>::value, static_cast<int>(b.value == 7));
}
