template<auto N> int item = sizeof(N);
template<> int item<1L> = 42;
template<auto A, auto B> constexpr bool same = false;
template<auto N> constexpr bool same<N, N> = true;

template<auto N> int& forwarded() {
    return item<N>;
}

template<auto... Ns> constexpr int arity = sizeof...(Ns);
template<auto... Ns> constexpr int arity<1L, Ns...> = 10 + sizeof...(Ns);

template<int N> int fixed = 0;
template<int N> struct Fixed { static constexpr int value = 0; };
template<> struct Fixed<1L> { static constexpr int value = 1; };
template<class T, bool B> struct Pick { static constexpr int value = 0; };
template<class T> struct Pick<T, true> { static constexpr int value = 1; };

static_assert(same<1, 1>);
static_assert(same<1L, static_cast<long>(1)>);
static_assert(!same<1, 1L>);
static_assert(!same<true, 1>);
static_assert(!same<'a', 97>);
static_assert(arity<1L, 2, true> == 12);
static_assert(arity<2, 2L, true> == 3);
static_assert(Fixed<1>::value == 1);
static_assert(Pick<int, true>::value == 1);

int main() {
    return &item<1> == &item<1L> || &item<1L> != &forwarded<1L>()
        || &item<1> != &forwarded<1>() || item<1L> != 42
        || item<1LL> != sizeof(long long) || &fixed<1L> != &fixed<1>;
}
