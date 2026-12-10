#include <cstdio>
#include <deque>
#include <memory>
#include <type_traits>
#include <utility>

template <class T, class Container = std::deque<T> >
struct Adaptor {
  using container_type = Container;
  using value_type = T;
  Container c;

  Adaptor() : c() {}
  explicit Adaptor(const Container& cont) : c(cont) {}
  Adaptor(const Adaptor& other) : c(other.c) {}
  Adaptor(Adaptor&& other) : c(std::move(other.c)) {}
  template <class Alloc,
            std::enable_if_t<std::uses_allocator<Adaptor::container_type, Alloc>::value, int> = 0>
  Adaptor(const Adaptor& other, const Alloc& alloc) : c(other.c, alloc) {}
  template <class Alloc,
            std::enable_if_t<std::uses_allocator<Adaptor::container_type, Alloc>::value, int> = 0>
  Adaptor(Adaptor&& other, const Alloc& alloc) : c(std::move(other.c), alloc) {}
};

template <class Container, class Alloc>
Adaptor(Container, Alloc) -> Adaptor<typename Container::value_type, Container>;

int main() {
  int failures = 0;
  Adaptor<int> a;
  a.c.push_back(1);
  std::allocator<int> alloc;
  Adaptor a1(a, alloc);
  if (!std::is_same<decltype(a1), Adaptor<int, std::deque<int> > >::value) ++failures;
  Adaptor a2(std::move(a), alloc);
  if (!std::is_same<decltype(a2), Adaptor<int, std::deque<int> > >::value) ++failures;
  std::printf("ctad_adaptor_alloc_copy=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
