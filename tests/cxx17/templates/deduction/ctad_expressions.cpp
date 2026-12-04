#include <cstdio>
#include <type_traits>

template <class T>
struct Box {
    T value;
    Box(T v) : value(v) {}
};

int main() {
    Box a(42);
    Box b{42};
    auto c = Box(42);
    auto d = Box{42};
    auto p = new Box(42);
    auto q = new Box{42};

    std::printf("values=%d%d%d%d%d%d\n", a.value, b.value, c.value, d.value, p->value, q->value);
    std::printf("types=%d%d%d%d\n",
                (int)std::is_same<decltype(c), Box<int> >::value,
                (int)std::is_same<decltype(d), Box<int> >::value,
                (int)std::is_same<decltype(p), Box<int>*>::value,
                (int)std::is_same<decltype(q), Box<int>*>::value);
    delete p;
    delete q;
}
