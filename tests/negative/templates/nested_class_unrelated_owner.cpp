template <class T> struct A {
    struct J { template <class U> struct N { U u; }; };
    struct I { N<int> make() { return N<int>{}; } };
};
int main() { A<int>::I i; i.make(); }
