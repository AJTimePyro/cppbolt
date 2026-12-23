// Same ambiguity: using in an intermediate base does not remove the second
// A subobject.
struct A { int x; };
struct X : A { using A::x; };
struct Y : A {};
struct Z : X, Y {};
int main() { Z z; z.x = 1; }
