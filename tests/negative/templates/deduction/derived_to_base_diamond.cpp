template <class T>
struct Base {
  T t;
};

struct B1 : Base<int> {};
struct B2 : Base<int> {};
struct Diamond : B1, B2 {};

template <class T>
void f(Base<T>&) {}

int main() {
  Diamond d;
  f(d);
  return 0;
}
