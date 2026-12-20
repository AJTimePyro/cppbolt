#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
template<class> struct Envelope {};
using X = Envelope<Bomb<int>>;
int main() {}
