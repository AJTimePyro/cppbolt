#include <cstdio>
// A deleted default constructor does not block a member initialized by
// NSDMI, and a class whose only constructor is the deleted default one
// accepts `{}` (clang++ and g++ agree on every row below).
struct DelOnly {
    int v = 3;
    DelOnly() = delete;
};
struct DelPlusInt {
    int v = 3;
    DelPlusInt() = delete;
    DelPlusInt(int x) : v(x) {}
};
struct OuterBraceEmpty { DelOnly in{}; };
struct OuterBraceValue { DelPlusInt in{7}; };
struct OuterUserCtor {
    DelOnly in{};
    OuterUserCtor() {}
};
struct OuterMemInit {
    DelPlusInt in;
    OuterMemInit() : in(9) {}
};
int main() {
    OuterBraceEmpty a;
    DelOnly direct{};
    OuterBraceValue b;
    OuterUserCtor e;
    OuterMemInit k;
    std::printf("%d %d %d %d %d\n", a.in.v, direct.v, b.in.v, e.in.v, k.in.v);
    return 0;
}
