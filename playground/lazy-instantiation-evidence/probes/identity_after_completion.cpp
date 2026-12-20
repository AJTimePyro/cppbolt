#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
template<class T, class U = T> struct Box { using type = T; };
template<class T> using A = Box<T>;
template<class, class> struct Same : std::false_type {};
template<class T> struct Same<T, T> : std::true_type {};
static_assert(Same<A<int>, Box<int, int>>::value);
static_assert(std::is_same<A<int>::type, int>::value);
static_assert(Same<Box<int>, Box<int, int>>::value);
int main() {}
