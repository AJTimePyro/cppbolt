struct A { template <class U> using type = U; };
struct B { template <class U> using type = U*; };
struct C : A, B {};
using X = C::type<int>;
int main() { return 0; }
