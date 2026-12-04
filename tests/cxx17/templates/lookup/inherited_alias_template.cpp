#include <cstdio>
#include <type_traits>

template <class A, class B> struct Pair { int v; };
template <class T> struct B1 { template <class U> using type = Pair<T, U>; };
template <class T> struct B2 { template <class U> using type = T; };
template <class T> struct M : B2<T> {};
template <class T> struct D : M<T> {};

template <class T> struct H : B2<T> { template <class U> using type = U; };

template <class T> struct Sp : B2<T> {};
template <> struct Sp<int> : B2<long> {};

struct Plain { template <class U> using type = U; };
template <class T> struct PD : Plain {};

template <class T> struct Use { using X = typename D<T>::template type<char>; };

template <class T, class = void> struct has_alias : std::false_type {};
template <class T>
struct has_alias<T, std::enable_if_t<(sizeof(typename T::template type<int>) > 0)>>
    : std::true_type {};

static_assert(std::is_same<D<int>::type<char>, int>::value, "two levels");
static_assert(std::is_same<H<int>::type<char>, char>::value, "hiding");
static_assert(std::is_same<Sp<int>::type<char>, long>::value, "specialization");
static_assert(std::is_same<PD<int>::type<char>, char>::value, "plain base");
static_assert(std::is_same<Use<int>::X, int>::value, "dependent use");
static_assert(std::is_same<B1<int>::type<char>, Pair<int, char> >::value, "base argument");
static_assert(has_alias<D<int> >::value, "sfinae");

int main() {
    typename B1<int>::type<char> p = {7};
    std::printf("%d %d %d\n", p.v, (int)std::is_same<Use<int>::X, int>::value,
                (int)has_alias<D<int> >::value);
}
