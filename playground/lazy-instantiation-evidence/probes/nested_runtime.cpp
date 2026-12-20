#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
template<class> struct Owner { using member = char; };
using X = Owner<Bomb<int>>::member;
int main() { return !std::is_same<X, char>::value; }
