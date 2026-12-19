template <class T>
struct A {
    template <class U>
    struct N {
        template <class V>
        struct M {
            V w;
        };
        typedef int MT;
    };
    typedef N<T> NT;
};

int main() {
    A<int>::NT::Missing x;
    (void)x;
    return 0;
}
