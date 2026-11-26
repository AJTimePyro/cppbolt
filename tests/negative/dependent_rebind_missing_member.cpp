struct NoRebind {};

template <class Alloc, class U>
struct BadRebind {
  typedef typename Alloc::template rebind<U>::other type;
};

int main() {
  typename BadRebind<NoRebind, double>::type x;
  (void)x;
  return 0;
}
