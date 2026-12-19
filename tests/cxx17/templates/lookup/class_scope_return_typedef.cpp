// A member function template's return type is looked up in class scope, so a
// class-scope typedef of a member class-template specialization resolves like
// it does for a non-template member ([basic.lookup.unqual]/8, [temp.mem]/1).
#include <cstdio>

template <class T> struct A {
  template <class U> struct N { U u; };
  typedef N<T> NT;

  template <class V> NT make(V v) { return NT{v}; }
  template <class V> NT make_named(V v) { return N<T>{v}; }
  template <class V> N<T> make_direct(V v) { return NT{v}; }
  template <class V> NT make_local(V v) {
    NT n;
    n.u = v;
    return n;
  }
  NT make_plain(int v) { return NT{v}; }
};

template <class T> struct Outer {
  template <class V> typename A<T>::NT forward(V v) { return typename A<T>::NT{v}; }
};

int main() {
  A<int> a;
  A<int>::NT n1 = a.make(8);
  std::printf("u=%d\n", n1.u);
  A<int>::NT n2 = a.make_named(9);
  std::printf("named=%d\n", n2.u);
  A<int>::NT n3 = a.make_direct(10);
  std::printf("direct=%d\n", n3.u);
  A<int>::NT n4 = a.make_local(11);
  std::printf("local=%d\n", n4.u);
  A<int>::NT n5 = a.make_plain(12);
  std::printf("plain=%d\n", n5.u);
  Outer<int> o;
  A<int>::NT n6 = o.forward(13);
  std::printf("forward=%d\n", n6.u);
  return 0;
}
