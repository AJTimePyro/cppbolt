#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
using X = std::conjunction<std::false_type, Bomb<int>>;
static_assert(X::value == false);
int main() {}
