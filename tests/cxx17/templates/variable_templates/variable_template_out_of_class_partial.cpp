namespace app {
template<class T> struct Holder {
    template<class U> static constexpr int value = 1;
};
template<class Renamed> template<class U>
constexpr int Holder<Renamed>::value<U*> = sizeof(Renamed) + sizeof(U);
}
static_assert(app::Holder<int>::value<char*> == sizeof(int) + sizeof(char));
static_assert(app::Holder<char>::value<char*> == 2);
static_assert(app::Holder<int>::value<char> == 1);

template<class... Ts> struct Packed {
    template<class U> static constexpr int value = 9;
};
template<class... Pack> template<class U>
constexpr int Packed<Pack...>::value<U*> = sizeof...(Pack);
template<int N> struct Number {
    template<class U> static constexpr int value = 9;
};
template<int K> template<class U>
constexpr int Number<K>::value<U*> = K;
static_assert(Packed<>::value<char*> == 0);
static_assert(Packed<int, char>::value<char*> == 2);
static_assert(Number<3>::value<char*> == 3);
int main() {}
