template <class T>
struct Inner {};
template <class T>
struct Outer {
  using tag = Inner<T>;
};

static_assert(Outer<Inner<int>>::tag::missing, "missing");

int main() {
  return 0;
}
