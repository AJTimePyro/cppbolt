struct A {
  void f() {
    Missing m;
    (void)m;
  }
};

int main() {
  return 0;
}
