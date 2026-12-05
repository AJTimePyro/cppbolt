#include <cstdio>

struct Pair {
    int values[2];
    constexpr Pair(int first, int second) : values{first, second} {}
};

constexpr Pair pair(3, 4);
static_assert(pair.values[0] == 3 && pair.values[1] == 4, "array member identity");

int main() { std::printf("%d %d\n", pair.values[0], pair.values[1]); }
