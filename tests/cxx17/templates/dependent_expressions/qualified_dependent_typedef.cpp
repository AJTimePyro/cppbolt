#include <cstdio>

// Qualified dependent typedefs in declarations, with and without
// 'typename'. cppbolt accepts the non-typename forms leniently;
// g++ requires 'typename' for both shapes below.
struct Tr {
    typedef char char_type;
    typedef Tr traits_type;
    static const int value = 7;
};

template <class T>
struct S {
    typedef typename T::traits_type traits_type;
    traits_type::char_type out;
    T::char_type out2;
    typename traits_type::char_type out3;
    int get() {
        traits_type::char_type local = 'x';
        T::char_type local2 = 'y';
        typename traits_type::char_type local3 = 'z';
        return local + local2 + local3 + T::value;
    }
    int loop() {
        int sum = 0;
        for (traits_type::char_type c = 'a'; c < 'c'; ++c) sum += c;
        for (int i = 0; i < 2; ++i) sum += 1;
        return sum;
    }
    traits_type::char_type id(traits_type::char_type x) { return traits_type::char_type(x + 1); }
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
    T::char_type c = T::char_type('q');
    return c + T::value + (int)T::char_type('A');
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
