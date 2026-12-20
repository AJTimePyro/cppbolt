#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
template<class T, class U = Bomb<T>> struct Owner {};
using X = Owner<int>;
int main() {}
