namespace constants { constexpr long one = 1; }
struct Holder { static constexpr long one = 1; };
template<class T, class U = void> struct Member { static constexpr long one = 1; };
template<class T> constexpr long named = 1;
template<auto N> int value = 0;
template<auto N, auto M = N + 0> int defaulted = 0;
template<auto N> int* forward() { return &value<N + 0>; }
static_assert(sizeof(1L + 0) == sizeof(long));
int main() {
    int* expected = &value<1L>;
    int* mixed = sizeof(long) == sizeof(int) ? &value<1UL> : expected;
    return expected != &value<constants::one>
        || expected != &value<Holder::one>
        || expected != &value<Member<int>::one>
        || expected != &value<(Member<int>::one + 0)>
        || expected != &value<named<int>>
        || expected != &value<(constants::one + 0)>
        || expected != &value<1L + 0>
        || expected != forward<1L>()
        || &value<0L> != forward<0L>()
        || &defaulted<1L> != &defaulted<1L, 1L>
        || &defaulted<1L> == &defaulted<1L, 1>
        || expected == &value<1>
        || &value<(true ? 1L : 0)> != expected
        || &value<(1L == 1)> != &value<true>
        || &value<(1u + 0L)> != mixed
        || &value<(-1 < 1u)> != &value<false>
        || &value<((0u - 1) > 0)> != &value<true>
        || &value<static_cast<long>(static_cast<unsigned char>(257))> != expected;
}
