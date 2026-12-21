#include <iostream>
#include <type_traits>

template <typename T>
int free_template(T) {
    static_assert(std::is_same<T, int>::value, "T must be int");
    static_assert(std::is_integral<T>::value, "T must be integral");
    return 1;
}

template <typename T>
struct Wrapper {
    template <typename U>
    T member_template(U) {
        static_assert(std::is_same<U, long>::value, "U must be long");
        static_assert(std::is_same<T, int>::value, "T must be int");
        return 2;
    }
};

// The condition is only checked at instantiation, so never calling this is fine.
template <typename T>
void never_instantiated() {
    static_assert(sizeof(T) == 0, "not instantiated");
}

int main() {
    int a = free_template(0);
    Wrapper<int> w;
    int b = w.member_template(0L);
    std::cout << a << " " << b << std::endl;
    return 0;
}
