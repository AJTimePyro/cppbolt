#include <cstdio>

enum Color { Red = 3, Blue = 4 };
static_assert(Red == 3 && Blue == 4, "enum constants");

constexpr int add(int a, int b = 3) { return a + b; }
static_assert(add(2) == 5, "default function argument");

constexpr int sum_range() {
    int values[3] = {1, 2, 3};
    int total = 0;
    for (int value : values) total += value;
    return total;
}
static_assert(sum_range() == 6, "range-based for");

constexpr int shadow() {
    int x = 1;
    { int x = 5; if (x == 5) return x; }
    return x;
}
static_assert(shadow() == 5, "nested scope");

constexpr int fallthrough(int x) {
    int result = 0;
    switch (x) {
        case 1: result += 1;
        case 2: result += 2; break;
        default: result = 9;
    }
    return result;
}
static_assert(fallthrough(1) == 3 && fallthrough(2) == 2 && fallthrough(3) == 9, "fallthrough");

int main() {
    std::printf("%d %d %d %d\n", add(2), sum_range(), shadow(), fallthrough(1));
}
