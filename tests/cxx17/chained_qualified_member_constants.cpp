#include <cstdio>
#include <type_traits>
#include <memory>

template <class T>
struct Inner {};
template <class T>
struct Outer {
  using tag = std::true_type;
};

template <class... Args>
struct VarBox {
  static constexpr int count = sizeof...(Args);
};

template <class... Args>
struct Wrap {
  using type = VarBox<Args...>;
};

template <class T>
typename std::enable_if<Outer<Inner<T>>::tag::value, int>::type pick(T) {
  return Wrap<T, double>::type::count;
}

static_assert(Outer<Inner<int>>::tag::value, "nested_no_std");
static_assert(std::allocator_traits<std::allocator<int>>::is_always_equal::value, "std_nested");
static_assert(Wrap<>::type::count == 0, "empty_wrap");
static_assert(Wrap<int, double>::type::count == 2, "two_wrap");

int main() {
  std::printf("o=%d s=%d w=%d p=%d\n",
              (int)Outer<Inner<int>>::tag::value,
              (int)std::allocator_traits<std::allocator<int>>::is_always_equal::value,
              Wrap<>::type::count,
              pick(1));
  return 0;
}
