#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
static_assert(std::disjunction<std::false_type, Bomb<int>>::value);
int main() {}
