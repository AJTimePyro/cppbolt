#include <cstdio>

constexpr int values[4] = {10, 20, 30, 40};

static_assert(*(values + 1) == 20, "pointer addition");
static_assert(*(values + 3) == 40, "pointer addition to last element");
static_assert(&values[3] - &values[1] == 2, "pointer subtraction");
static_assert(values + 4 == &values[0] + 4, "one past the end");
static_assert(values < values + 1, "pointer ordering");
static_assert(values + 1 <= values + 1, "pointer ordering equal");

constexpr int other[2] = {1, 2};
static_assert(values != other, "distinct arrays are unequal");

constexpr int global = 7;
constexpr const int& reference = global;
constexpr const int* through_reference = &reference;
static_assert(*through_reference == 7, "address of a reference");

int main() {
    std::printf("%d %d %d\n", *(values + 2), &values[3] - values, *through_reference);
}
