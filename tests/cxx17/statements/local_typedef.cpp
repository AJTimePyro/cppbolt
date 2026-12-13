#include <cstdio>

typedef int Outer;

template <class T>
struct Box {
    T value;
};

template <class T>
T roundtrip(T x) {
    typedef Box<T> Holder;
    Holder h;
    h.value = x;
    return h.value;
}

int main() {
    typedef int I;
    I a = 1;
    {
        // A block-scope typedef hides the outer one until the block ends.
        typedef double I;
        I b = 2.5;
        if (b != 2.5) return 1;
    }
    I c = 2;
    typedef int (*Fn)(int);
    Fn f = nullptr;
    (void)f;
    Outer o = 3;
    std::printf("%d %d %d %d\n", a, c, o, roundtrip(4));
    return 0;
}
