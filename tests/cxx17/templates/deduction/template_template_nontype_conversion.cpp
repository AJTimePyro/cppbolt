struct Constants {
    static constexpr long seven = 7L;
};

template <int N>
struct OnlyInt {};

template <long N>
struct OnlyLong {};

template <unsigned int N>
struct OnlyUInt {};

template <bool B>
struct Flag {};

template <short... Ns>
struct ShortPack {};

template <template <int> class F>
struct UseInt {
    using type = F<7L>;
};

template <template <int> class F>
struct UseStatic {
    using type = F<Constants::seven>;
};

template <template <long> class F>
struct UseLong {
    using type = F<7>;
};

template <template <unsigned int> class F>
struct UseUInt {
    using type = F<7>;
};

template <class T, template <T> class F>
struct DependentFormal {
    using type = F<7L>;
};

template <template <short...> class F>
struct UseShortPack {
    using type = F<1, 2L>;
};

template <class A, class B>
constexpr bool same = false;

template <class A>
constexpr bool same<A, A> = true;

static_assert(same<UseInt<OnlyInt>::type, OnlyInt<7>>);
static_assert(same<UseInt<OnlyLong>::type, OnlyLong<7L>>);
static_assert(same<UseStatic<OnlyInt>::type, OnlyInt<7>>);
static_assert(same<UseLong<OnlyLong>::type, OnlyLong<7L>>);
static_assert(same<UseUInt<OnlyUInt>::type, OnlyUInt<7u>>);
static_assert(same<DependentFormal<int, OnlyInt>::type, OnlyInt<7>>);
static_assert(same<UseShortPack<ShortPack>::type, ShortPack<1, 2>>);

Flag<true> flag_true;
Flag<0> flag_zero;
Flag<1> flag_one;

template <int N>
int fixed_fn() {
    return N;
}

template <int N, class = OnlyInt<N>>
int pick(int) {
    return 1;
}

template <long long N>
int pick(long long) {
    return 2;
}

int main() {
    return (fixed_fn<7L>() - 7) + (pick<1LL << 40>(0) - 2);
}
