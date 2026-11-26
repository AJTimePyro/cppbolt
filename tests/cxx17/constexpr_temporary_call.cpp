#include <cstdio>

struct Value {
    int number;
    constexpr Value(int n) : number(n) {}
    constexpr int get() const { return number; }
};

static_assert(Value(9).get() == 9, "call on a constexpr temporary");

int main() { std::printf("%d\n", Value(9).get()); }
