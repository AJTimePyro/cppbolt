template <template <class> class TT>
struct take {};

template <class T>
struct base {};

int main() {
  // A specialization is a type, not a template, even when it is the
  // injected-class-name of the enclosing template.
  take<base<int>> t;
  (void)t;
  return 0;
}
