#include <cstdio>

constexpr double ratio = 2.5;
constexpr float small = 1.5f;

static_assert(1.0 + 2.0 == 3.0, "float arithmetic");
static_assert(0.5 < 1.0, "float comparison");
static_assert(ratio > 2.0 && small == 1.5f, "constexpr floating variables");
static_assert((false && (1.0 / 0.0 > 0.0)) || true, "short circuit skips division");

int main() { std::printf("%.1f %.1f\n", ratio, small); }
