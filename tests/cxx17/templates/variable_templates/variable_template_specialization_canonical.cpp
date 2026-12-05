namespace scoped {
constexpr long one = 1;
constexpr int other = 7;
template<auto N, auto M = N + 0> int value = 0;
template<> int value<one> = 41;
template<> int value<1> = 42;
}

constexpr long other = 2;
template<> int scoped::value<other> = 43;
namespace scoped {
template<> int value<other> = 45;
}
template<auto N> int nullable = 0;
template<> int nullable<nullptr> = 44;

int main() {
    return scoped::value<1L, 1L> != 41 || scoped::value<1> != 42
        || &scoped::value<scoped::one> != &scoped::value<1L>
        || &scoped::value<1L> == &scoped::value<1>
        || scoped::value<2L> != 43 || scoped::value<7> != 45
        || nullable<nullptr> != 44;
}
