#include <cstdio>

constexpr int size() { return 3; }
template<int N> struct T { static constexpr int v = N; };

// An explicit specialization written for the literal value must also be
// selected by the equivalent call expression.
template<> struct T<3> { static constexpr int v = 99; };

static_assert(T<size()>::v == 99, "call argument matches explicit specialization");
static_assert(T<3>::v == 99, "literal argument matches explicit specialization");

int main() {
    std::printf("%d %d\n", T<size()>::v, T<3>::v);
}
