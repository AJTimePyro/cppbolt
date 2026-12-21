#include <cstdio>
#include <type_traits>
#include <utility>

struct ThrowingContainer {
  ThrowingContainer() { throw 42; }
  ThrowingContainer(const ThrowingContainer&) {}
  ThrowingContainer(ThrowingContainer&&) {}
  ThrowingContainer& operator=(const ThrowingContainer&) { return *this; }
  ThrowingContainer& operator=(ThrowingContainer&&) { return *this; }
};

struct ThrowingAssign {
  ThrowingAssign() {}
  ThrowingAssign(const ThrowingAssign&) {}
  ThrowingAssign(ThrowingAssign&&) noexcept {}
  ThrowingAssign& operator=(const ThrowingAssign&) { return *this; }
  ThrowingAssign& operator=(ThrowingAssign&&) {
    throw 7;
    return *this;
  }
};

template <class C>
struct Box {
  using inner_type = C;
  C c;

  Box() noexcept(std::is_nothrow_default_constructible<C>::value) {}
  Box(Box&& other) noexcept(std::is_nothrow_move_constructible<C>::value)
      : c(std::move(other.c)) {}
  Box& operator=(Box&& other) noexcept(std::is_nothrow_move_assignable<C>::value) {
    c = std::move(other.c);
    return *this;
  }
  template <class D>
  void assign(D&& d) noexcept(noexcept(std::declval<inner_type&>() = std::forward<D>(d))) {
    c = std::forward<D>(d);
  }
  void swap(Box& other) noexcept(std::is_nothrow_move_assignable<C>::value) {
    C tmp(std::move(c));
    c = std::move(other.c);
    other.c = std::move(tmp);
  }
};

template <class C>
void swap(Box<C>& a, Box<C>& b) noexcept(noexcept(a.swap(b))) {
  a.swap(b);
}

int main() {
  int failures = 0;

  // Order must not matter: a throwing specialization is queried before the
  // non-throwing one for some traits and after it for others.
  if (std::is_nothrow_default_constructible<Box<ThrowingContainer> >::value) ++failures;
  if (!std::is_nothrow_default_constructible<Box<int> >::value) ++failures;
  if (!std::is_nothrow_move_constructible<Box<int> >::value) ++failures;
  if (std::is_nothrow_move_constructible<Box<ThrowingContainer> >::value) ++failures;
  if (std::is_nothrow_move_assignable<Box<ThrowingContainer> >::value) ++failures;
  if (!std::is_nothrow_move_assignable<Box<int> >::value) ++failures;
  if (std::is_nothrow_move_assignable<Box<ThrowingAssign> >::value) ++failures;
  if (!std::is_same<Box<int>::inner_type, int>::value) ++failures;

  static_assert(noexcept(std::declval<Box<int>&>().assign(1)), "");
  static_assert(!noexcept(std::declval<Box<ThrowingAssign>&>().assign(
                    ThrowingAssign())),
                "");
  static_assert(noexcept(swap(std::declval<Box<int>&>(), std::declval<Box<int>&>())),
                "");
  static_assert(!noexcept(swap(std::declval<Box<ThrowingContainer>&>(),
                               std::declval<Box<ThrowingContainer>&>())),
                "");

  // A dependent noexcept(false) must let the exception escape at runtime
  // instead of terminating.
  int caught = 0;
  try {
    Box<ThrowingContainer> b;
  } catch (int x) {
    caught = x;
  }
  if (caught != 42) ++failures;

  caught = 0;
  try {
    Box<ThrowingAssign> b;
    b.assign(ThrowingAssign());
  } catch (int x) {
    caught = x;
  }
  if (caught != 7) ++failures;

  std::printf("dependent_noexcept_traits=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
