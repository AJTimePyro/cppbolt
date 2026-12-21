// Pseudo-destructor names must keep nested `::` inside template arguments.
#include <cstdio>
#include <deque>
#include <memory>
#include <memory_resource>
#include <vector>

namespace outer {
template <class T>
struct Box {
  T value;
};

template <class T>
struct Nested {
  T value;
};
} // namespace outer

namespace inner {
struct Tag {
  int id;
};
} // namespace inner

template <class T>
void destroy_member(T* p) {
  p->~T();
}

int main() {
  outer::Box<inner::Tag>* box = new outer::Box<inner::Tag>();
  box->value.id = 1;
  std::destroy_at(box);

  outer::Nested<inner::Tag>* nested = new outer::Nested<inner::Tag>();
  nested->value.id = 2;
  destroy_member(nested);

  using Vec = std::pmr::vector<int>;
  Vec** ptr = new Vec*;
  destroy_member(ptr);

  std::deque<std::pmr::vector<int>>* dq = new std::deque<std::pmr::vector<int>>();
  dq->push_back(Vec());
  std::destroy_at(dq);

  std::printf("nested_ns_destructor=%d\n", 1);
  return 0;
}
