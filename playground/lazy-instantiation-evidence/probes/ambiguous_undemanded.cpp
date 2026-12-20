#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
template<class, class> struct Amb;
template<class T> struct Amb<T, int> {};
template<class T> struct Amb<int, T> {};
using X = Amb<int, int>;
int main() {}
