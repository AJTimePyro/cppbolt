#include <cstdio>
constexpr int f() {
    int n = 1;
    { int n = 2; ++n; }
    for (int n = 3; n < 4; ++n) {}
    return n;
}
constexpr double total(bool add) {
    double value = 1.0;
    if (add) { value += 2.0; }
    return value;
}
static_assert(f() == 1);
static_assert(total(true) == 3.0 && total(false) == 1.0);
int main() { std::printf("%d\n", f()); }
