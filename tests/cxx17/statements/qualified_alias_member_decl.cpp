#include <cstdio>

template <class T>
struct S {
    typedef T* iterator;
};

using M = S<int>;

// Follow-up: a block-scope declaration of a function whose parameter is a
// member of an alias, `void f(M::iterator);`, is still rejected.
M::iterator global_it = 0;

int main() {
    M::iterator a = 0;
    M::iterator* pa = &a;
    using L = S<double>;
    L::iterator b = 0;
    L::iterator* pb = &b;
    std::printf("%d %d\n", pa != 0, pb != 0);
    return 0;
}
