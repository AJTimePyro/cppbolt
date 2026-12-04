int main() {
    constexpr int n = 3;
    static_assert(n == 4, "false local constant");
}
