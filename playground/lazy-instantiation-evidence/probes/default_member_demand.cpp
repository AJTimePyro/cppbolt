#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
template<class T, bool = Bomb<T>::value> struct Owner {};
using X = Owner<int>;
int main() {}
