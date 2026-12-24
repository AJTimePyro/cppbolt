// [expr.ref]/5: lookup is unambiguous ({A::x}, {Z}), but A is an ambiguous
// base of Z, so object access is ill-formed ([namespace.udecl]/18 note).
struct A { int x; };
struct X : A {};
struct Y : A {};
struct Z : X, Y { using X::x; };
int main() { Z z; z.x = 1; }
