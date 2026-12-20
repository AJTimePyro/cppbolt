#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
template<class T, class = void> struct HasMarker : std::false_type {};
template<class T> struct HasMarker<T, std::void_t<typename T::marker>> : std::true_type {};
struct Missing {};
struct Present { using marker = int; };
template<class T> struct MarkerIsInt : std::is_same<typename T::marker, int> {};
template<class T>
std::enable_if_t<std::conjunction<HasMarker<T>, MarkerIsInt<T>>::value, int>
check(T, int) { return 1; }
template<class T> int check(T, ...) { return 0; }
int main() { return check(Missing{}, 0) || !check(Present{}, 0); }
