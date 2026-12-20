#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
template<class T> using Invalid = typename T::missing;
using X = std::conjunction<std::false_type, Invalid<int>>;
int main() {}
