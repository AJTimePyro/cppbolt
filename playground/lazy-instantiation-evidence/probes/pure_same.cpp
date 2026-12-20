#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
template<class T> struct Box { static_assert(sizeof(T) == 0, "body"); };

template<class T> using A = Box<T>;
static_assert(std::is_same<A<int>, Box<int>>::value);
int main() {}
