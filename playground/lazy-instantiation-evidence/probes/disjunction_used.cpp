#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
using X = std::disjunction<std::true_type, Bomb<int>>;
static_assert(X::value == true);
int main() {}
