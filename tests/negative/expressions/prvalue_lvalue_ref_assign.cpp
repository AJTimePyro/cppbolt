struct S {
  S& operator=(int) & { return *this; }
};

S make_s() { return S(); }

int main() {
  make_s() = 1;
  return 0;
}
