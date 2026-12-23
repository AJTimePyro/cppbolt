#include <cstdio>
// [class.protected]: a protected member is accessible to members of the
// derived class, through a public or protected base path.
struct A {
protected:
    int x;
    A() : x(3) {}
};
struct B : A {
    int get() { return x; }
};
struct C : protected A {
    int get() { return x; }
};
int main() {
    B b;
    C c;
    std::printf("%d %d\n", b.get(), c.get());
}
