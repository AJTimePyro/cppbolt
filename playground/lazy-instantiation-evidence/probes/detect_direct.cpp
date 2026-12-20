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
int main() {
    return std::conjunction<HasMarker<Missing>, MarkerIsInt<Missing>>::value
        || !std::conjunction<HasMarker<Present>, MarkerIsInt<Present>>::value;
}
