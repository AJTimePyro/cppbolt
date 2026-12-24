struct A { int x; };
struct X : A {};
struct Y : A {};
struct Z : X, Y { int run() { return x; } };
int main() { Z z; return z.run(); }
