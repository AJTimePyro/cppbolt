#include <cstdio>

constexpr int rv = 9;
template<const int& R> struct Ref {
    static constexpr int get() { return R; }
};

static_assert(Ref<rv>::get() == 9, "member call through a reference argument");

template<class T> struct Value {
    static constexpr int get() { return 7; }
};
static_assert(Value<int>::get() == 7, "class template constexpr method");

int main() {
    std::printf("%d %d\n", Ref<rv>::get(), Value<int>::get());
}
