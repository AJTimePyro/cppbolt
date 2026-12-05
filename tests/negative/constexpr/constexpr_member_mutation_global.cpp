struct S {
    int value;
    constexpr S(int n) : value(n) {}
    constexpr void set(int n) { value = n; }
    constexpr int get() const { return value; }
};
S global_s(1);
constexpr int f() {
    global_s.set(5);
    return global_s.get();
}
static_assert(f() == 5, "global object must not mutate in a constant expression");
int main() {}
