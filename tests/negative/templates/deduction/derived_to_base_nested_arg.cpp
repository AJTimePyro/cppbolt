template <class T>
struct Base {
  T t;
};

template <class T>
struct Wrap {
  T inner;
};

struct D : Base<int> {};

template <class T>
void f(Wrap<Base<T> >) {}

template <class T>
void g(Base<T>**) {}

int main() {
  Wrap<D> w;
  f(w);
  D d;
  D* p = &d;
  g(&p);
  return 0;
}
