#include <stdio.h>

template<class...> using void_t = void;

template<class T, class = void> inline const bool has_type = false;
template<class T> inline const bool has_type<T, void_t<typename T::type>> = true;

struct Has { using type = int; };
struct Missing {};

template<class T, class U> constexpr bool exact_type = false;
template<class T> constexpr bool exact_type<T, typename T::type> = true;

template<class T> struct Member {
    template<class U> static constexpr int size = sizeof(T);
    template<class U> static constexpr int size<U*> = sizeof(T) + sizeof(U);
};

template<class T, bool = false> struct Choose { static constexpr int value = 0; };
template<class T> struct Choose<T, true> { static constexpr int value = 1; };

static_assert(!has_type<Missing>);
static_assert(has_type<Has, void>);
static_assert(!has_type<Has, int>);
static_assert(!has_type<int>);
static_assert(exact_type<Has, int>);
static_assert(!exact_type<Has, char>);
static_assert(!exact_type<int, char>);
static_assert(Choose<Has, has_type<Has>>::value == 1);
static_assert(Member<char>::size<char*> == 2);

int main() {
    printf("%d %d %d %d\n", has_type<Has>, has_type<Missing, void>,
           Member<char>::size<char>, Member<char>::size<char*>);
}
