#include <cstdio>

// Qualified dependent typedefs in declarations with explicit 'typename'
// (strict C++17; P0634R3 implicit typename is a C++20 feature).
struct Tr {
    typedef char char_type;
    typedef Tr traits_type;
    static const int value = 7;
};

template <class T>
struct S {
    typedef typename T::traits_type traits_type;
    typename traits_type::char_type out;
    typename T::char_type out2;
    typename traits_type::char_type out3;
    int get() {
        typename traits_type::char_type local = 'x';
        typename T::char_type local2 = 'y';
        typename traits_type::char_type local3 = 'z';
        return local + local2 + local3 + T::value;
    }
    int loop() {
        int sum = 0;
        for (typename traits_type::char_type c = 'a'; c < 'c'; ++c) sum += c;
        for (int i = 0; i < 2; ++i) sum += 1;
        return sum;
    }
    typename traits_type::char_type id(typename traits_type::char_type x) {
        return typename traits_type::char_type(x + 1);
    }
};

struct Counter {
    static int n;
    int operator()() { return ++n; }
};
int Counter::n = 0;

template <class T>
int expr_stmt() {
    T::value;
    int r = T::value;
    return r + (int)sizeof(typename T::char_type) + (int)sizeof(T::value);
}

template <class T>
int functional_cast() {
    typename T::char_type c = typename T::char_type('q');
    return c + T::value + (int)typename T::char_type('A');
}

int main() {
    S<Tr> s;
    s.out = 'a';
    s.out2 = 'b';
    s.out3 = 'c';
    printf("%c%c%c get=%d loop=%d expr=%d cast=%d fc=%d id=%d\n",
           s.out, s.out2, s.out3, s.get(), s.loop(), expr_stmt<Tr>(),
           (int)Counter()(), functional_cast<Tr>(), (int)s.id('a'));
    return 0;
}
