#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
static_assert(std::conjunction_v<std::false_type, Bomb<int>> == false);
int main() {}
