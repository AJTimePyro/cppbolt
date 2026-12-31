struct B {
    int x;
    constexpr B(int v) : x(v) {}
};
constexpr int bad() {
    B{9}.x = 1;
    return 0;
}
static_assert(bad() == 0);
int main() { return 0; }
