#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
using X = std::conditional_t<true, int, Bomb<int>>;
static_assert(std::is_same<X, int>::value);
int main() {}
