#include <iterator>
#include <new>
#include <vector>

static int attempts;
static int outstanding;
static int fail_at;

template<class T> struct Alloc {
  using value_type = T;
  Alloc() {}
  template<class U> Alloc(const Alloc<U>&) {}
  T* allocate(std::size_t n) {
    if (++attempts == fail_at)
      throw std::bad_alloc();
    T* p = static_cast<T*>(::operator new(n * sizeof(T)));
    ++outstanding;
    return p;
  }
  void deallocate(T* p, std::size_t) {
    --outstanding;
    ::operator delete(p);
  }
};
template<class T, class U> bool operator==(const Alloc<T>&, const Alloc<U>&) { return true; }
template<class T, class U> bool operator!=(const Alloc<T>&, const Alloc<U>&) { return false; }

struct Input {
  using iterator_category = std::input_iterator_tag;
  using value_type = bool;
  using difference_type = std::ptrdiff_t;
  using pointer = const bool*;
  using reference = const bool&;

  pointer position;
  reference operator*() const { return *position; }
  Input& operator++() { ++position; return *this; }
  Input operator++(int) { Input old = *this; ++*this; return old; }
  bool operator==(const Input& other) const { return position == other.position; }
  bool operator!=(const Input& other) const { return !(*this == other); }
};

int main() {
  using Bits = std::vector<bool, Alloc<bool>>;
  bool values[80] = {true};
  fail_at = 2;
  {
    Bits bits(values, values + 80);
    if (attempts != 1 || bits.size() != 80 || !bits[0] || bits[79])
      return 1;
  }
  if (outstanding != 0)
    return 2;

  attempts = 0;
  fail_at = 0;
  {
    Bits bits(Input{values}, Input{values + 80});
    if (bits.size() != 80 || !bits[0] || bits[79])
      return 3;
  }
  const int input_allocations = attempts;
  for (int failure = 1; failure <= input_allocations; ++failure) {
    attempts = 0;
    fail_at = failure;
    try {
      Bits bits(Input{values}, Input{values + 80});
      return 4;
    } catch (const std::bad_alloc&) {
      if (outstanding != 0 || attempts != failure)
        return 5;
    }
  }
  return 0;
}
