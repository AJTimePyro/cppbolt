double value() { return 2.5; }
struct S { double d; S(double v) : d(v) {} };
int main() {
    constexpr S s(value());
    static_assert(s.d == 2.5, "non-constexpr initializer");
}
