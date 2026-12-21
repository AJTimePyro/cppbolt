template <class T>
struct Base {
  T t;
};

struct Priv : private Base<int> {};

template <class T>
void f(Base<T>&) {}

int main() {
  Priv p;
  f(p);
  return 0;
}
