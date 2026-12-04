struct S {
    int value;
    constexpr S(int n) : value(n) {}
    constexpr void set(int n) { value = n; }
};
constexpr int f() {
    const S s(1);
    s.set(5);
    return 0;
}
static_assert(f() == 0, "const object must not mutate");
int main() {}
