// A dependent template name used as a type requires `template`.
struct Outer { template <class T> struct Inner { T value; }; };
template <class X> void f() {
  typename X::Inner<int> a;
  (void)a;
}
int main() { f<Outer>(); }
