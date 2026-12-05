struct S { double d; constexpr S(double v) : d(v) {} };
int main() {
    constexpr S s(2.5);
    static_assert(s.d == 3.0, "false floating field");
}
