template <class T>
struct Base {
  T t;
};

struct AmbPriv : private Base<int>, public Base<double> {};

template <class T>
void f(Base<T>&) {}

int main() {
  AmbPriv a;
  f(a);
  return 0;
}
