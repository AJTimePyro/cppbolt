// Using does not resolve the inherited ambiguity for non-static members.
struct A { int x; };
struct X : A {};
struct Y : A {};
struct Z : X, Y {
  using X::x;
  int run() { auto f = [this]() { return x; }; return f(); }
};
int main() { Z z; return z.run(); }
