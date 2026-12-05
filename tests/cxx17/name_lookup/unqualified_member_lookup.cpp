// Unqualified calls resolve to members of the current class and its bases,
// for templates and non-templates, static and non-static.
#include <cstdio>

struct Base {
  template <class T> static T sg(T x) { return x + 1; }
  template <class T> T ng(T x) { return x + 2; }
  static int plain(int x) { return x + 3; }
};

struct Derived : Base {
  static int callStatic(int x) { return sg(x); }
  static int callStaticExplicit(int x) { return sg<int>(x); }
  static int callPlain(int x) { return plain(x); }
  int callMember(int x) { return ng(x); }
  int callMemberExplicit(int x) { return ng<int>(x); }
  template <class T> static T callFromTemplate(T x) { return sg<T>(x); }
};

template <class T> struct Enclosing {
  template <class U> static U helper(U x) { return x + 5; }
  static int wrapped(int x) { return helper(x); }
};

int main() {
  Derived d;
  std::printf("static=%d %d %d member=%d %d tmpl=%d enclosing=%d\n",
              Derived::callStatic(1), Derived::callStaticExplicit(2),
              Derived::callPlain(3), d.callMember(4), d.callMemberExplicit(5),
              (int)Derived::callFromTemplate<int>(6),
              (int)Enclosing<double>::wrapped(7));
  return 0;
}
