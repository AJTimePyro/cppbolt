#include <cstdio>

// A member template or typedef reached through a class-scope alias of a
// member class template resolves in the instantiated owner's scope.
template <class T>
struct A {
    template <class U>
    struct N {
        template <class V>
        struct M {
            V w;
        };
        typedef int MT;
        enum I { i = 3 };
    };
    typedef N<T> NT;
};

int main() {
    A<int>::NT::M<int> m{4};
    A<int>::NT::MT x = 3;
    std::printf("%d %d\n", m.w, x);
    std::printf("%d\n", (int)A<int>::NT::i);
    A<int>::N<int>::M<int> m2{5};
    std::printf("%d\n", m2.w);
    A<int> a;
    A<int>::NT::MT y = 6;
    std::printf("%d\n", y);
    (void)a;
    return 0;
}
