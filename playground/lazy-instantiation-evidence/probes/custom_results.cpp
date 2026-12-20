#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
template<int V, class Tag> struct Operand { static constexpr int value = V; using type = Tag; };
using A = Operand<2, int>;
using B = Operand<0, float>;
using C = Operand<3, char>;
using X = std::conjunction<A, B, Bomb<int>>;
using Y = std::disjunction<B, C, Bomb<int>>;
using Z = std::conjunction<A, C>;
static_assert(X::value == 0 && Y::value == 3 && Z::value == 3);
static_assert(std::is_same<X::type, float>::value);
static_assert(std::is_same<Y::type, char>::value);
static_assert(std::is_same<Z::type, char>::value);
int main() {}
