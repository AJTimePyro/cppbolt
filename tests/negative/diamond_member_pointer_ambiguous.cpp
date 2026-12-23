// &Z::x names A::x (class A); converting A::* to Z::* is ambiguous.
struct A { int x; };
struct X : A {};
struct Y : A {};
struct Z : X, Y { using X::x; };
int main() { int Z::* p = &Z::x; (void)p; }
