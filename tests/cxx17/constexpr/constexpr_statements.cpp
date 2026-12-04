#include <cstdio>

constexpr int sum_for(int n) { int s = 0; for (int i = 0; i < n; ++i) s += i; return s; }
constexpr int sum_while(int n) { int s = 0; int i = 0; while (i < n) { s += i; i = i + 1; } return s; }
constexpr int sum_do() { int i = 0; do { i += 2; } while (i < 5); return i; }
constexpr int mutate() { int x = 1; x = 4; x *= 3; return x; }
constexpr int pick(int x) { switch (x) { case 1: return 10; case 2: return 20; default: return 0; } }
constexpr int with_break() { int s = 0; for (int i = 0; i < 10; ++i) { if (i == 4) break; s += i; } return s; }
constexpr int with_continue() { int s = 0; for (int i = 0; i < 5; ++i) { if (i % 2 == 0) continue; s += i; } return s; }

static_assert(sum_for(10) == 45, "for loop");
static_assert(sum_while(5) == 10, "while loop");
static_assert(sum_do() == 6, "do-while loop");
static_assert(mutate() == 12, "assignment");
static_assert(pick(2) == 20, "switch");
static_assert(with_break() == 6, "break");
static_assert(with_continue() == 4, "continue");

int main() {
    std::printf("%d %d %d %d %d %d %d\n",
                sum_for(10), sum_while(5), sum_do(), mutate(), pick(2),
                with_break(), with_continue());
}
