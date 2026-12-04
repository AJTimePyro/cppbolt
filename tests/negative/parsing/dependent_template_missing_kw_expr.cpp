// A dependent template name used as a callee requires `template`.
struct A { template <class T> static T make(T x) { return x + 1; } };
template <class X> void f() {
  int v = X::make<int>(3);
  (void)v;
}
int main() { f<A>(); }
