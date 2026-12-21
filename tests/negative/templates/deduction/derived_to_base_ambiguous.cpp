template <class T>
struct Base {
  T t;
};

struct D : Base<int>, Base<double> {};

template <class T>
void f(Base<T>&) {}

int main() {
  D d;
  f(d);
  return 0;
}
