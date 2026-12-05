#include <cstdio>

constexpr int rv = 9;
constexpr int other = 9;

template<const int& R> struct Ref {
    static constexpr int v = 0;
    static constexpr int get() { return R; }
};
template<> struct Ref<rv> {
    static constexpr int v = 1;
    static constexpr int get() { return 99; }
};

static_assert(Ref<rv>::v == 1, "explicit specialization value");
static_assert(Ref<other>::v == 0, "distinct reference identity");
static_assert(Ref<rv>::get() == 99, "explicit specialization member");
static_assert(Ref<other>::get() == 9, "primary member");

template<int N> struct T { static constexpr int v = N; };
template<> struct T<3> { static constexpr int v = 99; };
constexpr int three() { return 3; }
static_assert(T<three()>::v == 99, "equivalent call argument");

template<class X, int N> struct P { static constexpr int v = 1; };
template<class X> struct P<X, 0> { static constexpr int v = 2; };
static_assert(P<int, 0>::v == 2, "partial specialization");

constexpr int global = 5;
template<const int* Ptr> struct Q { static constexpr int v = *Ptr; };
static_assert(Q<&global>::v == 5, "pointer argument");

int main() {
    std::printf("%d %d %d %d\n", Ref<rv>::v, Ref<other>::v, Ref<rv>::get(), T<three()>::v);
}
