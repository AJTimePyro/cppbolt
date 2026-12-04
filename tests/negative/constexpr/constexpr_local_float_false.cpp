int main() {
    constexpr double d = 2.5;
    static_assert(d == 3.0, "false local float");
}
