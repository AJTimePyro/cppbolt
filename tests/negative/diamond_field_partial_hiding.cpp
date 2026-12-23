// B::x hides V::x on one path only; the other path still sees A::x?
// Simpler: one path hides, the other does not -> ambiguous.
struct A { int x; };
struct X : A { int x; };
struct Y : A {};
struct Z : X, Y {};
int main() { Z z; z.x = 1; }
