#include <vector>
#include <cstdio>
struct X {
  static bool fail;
  static int countdown;
  X() { if (fail) throw 7; }
  X(const X&) { if (countdown == 0) throw 8; if (countdown > 0) --countdown; }
  X(X&&) noexcept = default;
  X& operator=(const X&) = default;
  X& operator=(X&&) = default;
};
bool X::fail = false;
int X::countdown = -1;
template<class T> struct A : std::allocator<T> {
  using propagate_on_container_copy_assignment = std::true_type;
  template<class U> struct rebind { using other = A<U>; };
  int label;
  explicit A(int n = 0) : label(n) {}
  bool operator==(const A&) const { return true; }
  bool operator!=(const A&) const { return false; }
};
int main() {
  std::vector<X> v(1);
  auto cap = v.capacity();
  X::fail = true;
  try { v.resize(cap + 1); } catch (int) {}
  printf("resize preserved capacity %d\n", v.capacity() == cap);
  X::fail = false;
  std::vector<X> w(1);
  w.reserve(8);
  X value;
  X::countdown = 1;
  try { w.insert(w.end(), 3, value); } catch (int) {}
  printf("insert preserved size %d\n", w.size() == 1);
  std::vector<int,A<int>> a{A<int>(1)}, b{A<int>(2)};
  a = b;
  printf("allocator copied %d\n", a.get_allocator().label == 2);
}
