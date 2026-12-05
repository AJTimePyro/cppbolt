#include <cstdio>

constexpr int base = 5;
constexpr int pick(int) { return 1; }
constexpr int pick(long) { return 2; }
constexpr int add_base(int x) { return x + base; }
constexpr int count_down(int n) { return n == 0 ? 0 : count_down(n - 1) + 1; }

static_assert(pick(1) == 1, "int overload");
static_assert(pick(1L) == 2, "long overload");
static_assert(add_base(2) == 7, "namespace constant in call body");
static_assert(count_down(64) == 64, "recursion deeper than the old limit");

int main() {
    std::printf("%d %d %d %d\n", pick(1), pick(1L), add_base(2), count_down(64));
}
