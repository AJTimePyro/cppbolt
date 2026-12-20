#include <type_traits>
template<class T> struct Bomb {
    static_assert(sizeof(T) == 0, "Bomb instantiated");
    static constexpr bool value = true;
};
template<class T> struct Node { Node<T>* next; };
int main() { Node<int> n{}; return n.next != nullptr; }
