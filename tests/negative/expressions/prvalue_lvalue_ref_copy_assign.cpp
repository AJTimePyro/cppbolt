struct S {
  S() = default;
  S(const S&) = default;
  S& operator=(const S&) & { return *this; }
};

S make_s() { return S(); }

int main() {
  S s;
  make_s() = s;
  return 0;
}
