#include <cstdio>

// [expr.unary.op]/4 and [class.member.lookup]/12: taking the address of an
// inherited member yields a pointer to member of the class that declares it,
// not of the class named in the id-expression.
struct B {
    int x;
    int get() { return x; }
};
struct D : B {};

int main() {
    int B::* pb = &D::x;
    int (B::*pmf)() = &D::get;
    D d;
    d.x = 7;
    std::printf("%d %d\n", d.*pb, (d.*pmf)());
}
