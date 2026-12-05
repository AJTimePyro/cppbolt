#include <cstdio>

template<auto N> struct Box { static constexpr auto value = N; };

constexpr int fold() { return 3; }
constexpr auto global = fold() + 4;

static_assert(Box<fold()>::value == 3, "const auto from constexpr call");
static_assert(Box<7>::value == 7, "const auto from literal");
static_assert(global == 7, "const auto global");

int main() {
    std::printf("%d %d\n", global, Box<7>::value);
}
