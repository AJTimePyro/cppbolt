#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
template<class> struct Forward;
using X = std::conjunction<std::false_type, Forward<int>>;
int main() { return X::value; }
