#include <cstdio>

constexpr int value = 4;
constexpr bool skipped = false && (1 / 0) == 0;
constexpr bool taken = true || (1 / 0) == 1;

static_assert(!skipped, "rhs of && must not be evaluated");
static_assert(taken, "rhs of || must not be evaluated");
static_assert(false ? (1 / 0) == 0 : true, "untaken ternary arm");

struct S { int m; };
constexpr int S::* pm = &S::m;
constexpr int* null_ptr = nullptr;
static_assert(pm == &S::m, "member pointer identity");
static_assert(pm != nullptr, "member pointer vs null");
static_assert(null_ptr == nullptr, "null pointer identity");

int main() {
    std::printf("%d %d %d\n", (int)skipped, (int)taken, value);
}
