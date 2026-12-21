// A class-scope typedef of a member class-template specialization names the
// same type as the specialization itself: A<int>::NT is A<int>::N<int>.
#include <cstdio>
#include <type_traits>

template <class T> struct A {
  template <class U> struct N { U u; };
  template <class U> struct M { U v; };
  template <class U> using Alias = N<U>;

  typedef N<T> NT;
  typedef NT NT2;
  typedef N<int> NInt;
  typedef Alias<T> AT;
  typedef N<M<T>> NestedArg;

  NT g() { return NT{7}; }
  int local() { NT n{4}; return n.u; }
  NT f{5};
  static int take(NT n) { return n.u; }
};

template <class T> using X = typename A<T>::NT;

template <class T> int dep(typename A<T>::NT n) { return n.u; }

template <class T> struct Holder {
  typename A<T>::NT n{7};
};

template <class T> struct HolderAlias {
  typedef typename A<T>::NT MyNT;
  MyNT x{5};
};

int main() {
  A<int> a;
  A<int>::NT n1 = a.g();
  std::printf("nt1=%d\n", n1.u);
  A<int>::NT n2{5};
  std::printf("nt2=%d\n", n2.u);
  std::printf("local=%d\n", a.local());
  std::printf("field=%d\n", a.f.u);
  A<int>::AT n3{8};
  std::printf("alias=%d\n", n3.u);
  A<int>::NInt n4{6};
  std::printf("nondep=%d\n", n4.u);
  A<int>::NT2 n5{5};
  std::printf("chain=%d\n", n5.u);
  std::printf("param=%d\n", A<int>::take(n2));
  A<int>::NT* p = &n2;
  std::printf("ptr=%d\n", p->u);
  A<int>::NT arr[2] = {{1}, {2}};
  std::printf("array=%d %d\n", arr[0].u, arr[1].u);
  X<int> x{5};
  std::printf("alias_use=%d\n", x.u);
  std::printf("dep=%d\n", dep<int>(n5));
  Holder<int> h;
  std::printf("member=%d\n", h.n.u);
  HolderAlias<int> h2;
  std::printf("member_alias=%d\n", h2.x.u);
  A<int>::NestedArg na{};
  na.u.v = 5;
  std::printf("nested_arg=%d\n", na.u.v);
  std::printf("is_same=%d %d\n",
              (int)std::is_same<A<int>::NT, A<int>::N<int>>::value,
              (int)std::is_same<A<int>::NT, A<int>::N<long>>::value);
  return 0;
}
