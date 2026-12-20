#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
namespace N { template<class T, class U = T> struct Box {
    static_assert(sizeof(T) == 0, "Box body instantiated");
}; }
template<class T> using A = N::Box<T>;
template<class, class> struct Same : std::false_type {};
template<class T> struct Same<T, T> : std::true_type {};
static_assert(Same<A<int>, N::Box<int, int>>::value);
int main() {}
