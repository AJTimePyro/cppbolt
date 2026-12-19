#include <cstdio>

// A static data member whose class-template type is reached through a
// class-scope alias, with and without an out-of-class definition.
template <class T>
struct N {
    T u;
    N() : u(42) {}
    N(T v) : u(v) {}
};

struct Tracked {
    int id;
    Tracked(int i) : id(i) { std::printf("ctor %d\n", id); }
    ~Tracked() { std::printf("dtor %d\n", id); }
};

template <class T>
struct A {
    template <class U>
    struct Inner {
        U u;
        Inner() : u(5) {}
        Inner(U v) : u(v) {}
    };
    typedef Inner<T> NT;
    static NT s;
    static NT defaulted;
    static int plain;
    static const int constant = 11;
    static N<T> direct;
    static Tracked tracked;
};

template <class T>
typename A<T>::NT A<T>::s{7};

template <class T>
typename A<T>::NT A<T>::defaulted;

template <class T>
int A<T>::plain = 3;

template <class T>
N<T> A<T>::direct{8};

template <class T>
Tracked A<T>::tracked{1};

template <class T>
struct C {
    static const int k;
};

template <class T>
const int C<T>::k = 9;

int main() {
    std::printf(
        "s=%d defaulted=%d plain=%d constant=%d direct=%d k=%d\n",
        A<int>::s.u,
        A<int>::defaulted.u,
        A<int>::plain,
        A<int>::constant,
        A<int>::direct.u,
        C<int>::k);
    std::printf("tracked=%d\n", A<int>::tracked.id);
    return 0;
}
