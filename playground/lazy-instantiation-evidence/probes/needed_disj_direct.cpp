#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
int main() { return !std::disjunction<std::false_type, Bomb<int>>::value; }
