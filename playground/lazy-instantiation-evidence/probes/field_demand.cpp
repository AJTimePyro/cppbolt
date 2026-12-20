#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
template<class T> struct Small { T data[11]; };
template<class T> struct Wrap { T field; };
int main() { return sizeof(Wrap<Small<char>>) != 11; }
