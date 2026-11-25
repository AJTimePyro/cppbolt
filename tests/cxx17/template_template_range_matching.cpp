template <bool N> struct Flag {};
template <char N> struct Ch {};
template <short N> struct Sh {};
template <int N> struct Int {};

template <template <bool> class C> struct FromChar { using type = C<1>; };
template <template <char> class C> struct FromInt { using type = C<2>; };
template <template <short> class C> struct FromInt2 { using type = C<3>; };

template <class A, class B> constexpr bool same = false;
template <class T> constexpr bool same<T, T> = true;

static_assert(same<FromChar<Ch>::type, Ch<1>>);
static_assert(same<FromInt<Int>::type, Int<2>>);
static_assert(same<FromInt2<Int>::type, Int<3>>);

int main() {}
