struct S { int value; constexpr S(int n) : value(n) {} };
int main() {
    constexpr S s(4);
    static_assert(s.value == 5, "false constexpr object field");
}
