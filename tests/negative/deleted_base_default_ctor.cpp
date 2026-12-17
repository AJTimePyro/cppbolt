struct B {
  B() = delete;
  B(int) {}
};

struct D : B {};

int main() {
  D d;
  (void)d;
  return 0;
}
