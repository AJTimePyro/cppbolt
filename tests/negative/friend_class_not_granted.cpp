struct A {
private:
  int x;
};

struct B {
  void f(A& a) { a.x = 1; }
};

int main() {
  A a;
  B b;
  (void)a;
  (void)b;
  return 0;
}
