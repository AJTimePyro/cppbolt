// [class.member.lookup]/8: two distinct declarations A::x in the lookup set.
struct A { int x; };
struct X : A {};
struct Y : A {};
struct Z : X, Y {};
int main() { Z z; z.x = 1; }
