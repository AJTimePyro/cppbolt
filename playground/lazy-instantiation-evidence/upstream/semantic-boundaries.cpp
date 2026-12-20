#include <type_traits>

template<class...> struct Box {};
template<class T, class U = T> struct Body {
    using bad = typename T::missing;
};
template<class T> using BodyAlias = Body<T>;
template<class T, class U = typename T::missing> struct Default {};

using ViaAlias = Box<BodyAlias<int>>;
using ViaDefault = Box<Body<int>>;
using Explicit = Box<Body<int, int>>;
static_assert(std::is_same_v<ViaAlias, ViaDefault>);
static_assert(std::is_same_v<ViaDefault, Explicit>);
template<class> struct Pick;
template<class T> struct Pick<Box<Body<T, T>>> : std::true_type {};
static_assert(Pick<ViaAlias>::value);

#if CASE == 1
using InvalidDefault = std::conjunction<std::false_type, Default<int>>;
#elif CASE == 2
using LookupDemandsBody = std::conjunction<std::false_type, Body<int>::bad>;
#elif CASE == 3
static_assert(std::conjunction<std::true_type, Body<int>>::value);
#elif CASE == 4
template<class T> using InvalidAlias = typename T::missing;
using InvalidUnusedAlias = std::disjunction<std::true_type, InvalidAlias<int>>;
#elif CASE == 5
struct Missing {};
template<class T> auto detect(int) -> std::enable_if_t<
    std::conjunction_v<std::is_integral<T>, Body<T>>, int>;
template<class> char detect(...);
static_assert(std::is_same_v<decltype(detect<Missing>(0)), char>);
#endif

#if CASE == 6 || CASE == 7
template<class, class> struct Ambiguous;
template<class T> struct Ambiguous<T, int> : std::true_type {};
template<class T> struct Ambiguous<int, T> : std::true_type {};
using BothMatch = Ambiguous<int, int>;
template<class, class> struct Eq : std::false_type {};
template<class T> struct Eq<T, T> : std::true_type {};
static_assert(Eq<BothMatch, Ambiguous<int, int>>::value);
#if CASE == 7
static_assert(BothMatch::value);
#endif
#endif
