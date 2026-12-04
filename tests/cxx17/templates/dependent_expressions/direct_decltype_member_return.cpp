#include <cstdio>

template <class T>
T&& my_declval() noexcept;

struct Plain {
    int x;
    decltype(x + 1) next() const { return x + 1; }
    static decltype(1 + 2.0) ratio() { return 1.5; }
};

template <class T>
struct DetectAlloc {
    template <class U>
    static decltype(my_declval<U&>().allocate(1), int()) test(int);
    template <class U>
    static char test(...);
    static constexpr bool value = sizeof(test<T>(0)) == sizeof(int);
};

struct GoodAlloc {
    int* allocate(int) { return nullptr; }
};
struct BadAlloc {};

template <class T>
struct Adder {
    T base;
    template <class U>
    decltype(my_declval<T>() + my_declval<U>()) add(U u) const {
        return base + u;
    }
};

static_assert(DetectAlloc<GoodAlloc>::value, "has allocate");
static_assert(!DetectAlloc<BadAlloc>::value, "no allocate");

int main() {
    Plain p{10};
    Adder<int> a{5};
    std::printf("%d %d %d\n", p.next(), DetectAlloc<GoodAlloc>::value ? 1 : 0, a.add(7));
    return 0;
}
