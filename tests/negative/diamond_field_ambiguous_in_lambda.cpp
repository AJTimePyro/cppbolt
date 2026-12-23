struct A { int x; };
struct X : A {};
struct Y : A {};
struct Z : X, Y {
  int run() { auto f = [this]() { return x; }; return f(); }
};
int main() { Z z; z.x = 1; return z.run(); }
