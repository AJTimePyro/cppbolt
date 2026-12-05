#include <cstdio>

constexpr double twice(double value) { return value * 2.0; }
constexpr double accumulate() {
    double total = 1.5;
    total += 0.5;
    total + 1.0;
    return total;
}

struct Measure {
    double amount;
    constexpr Measure(double value) : amount(value) {}
    constexpr double get() const { return amount; }
};

constexpr Measure measure(2.25);
constexpr double samples[3] = {1.5, 2.5, 3.5};

static_assert(twice(1.5) == 3.0, "constexpr float call");
static_assert(accumulate() == 2.0, "float local mutation");
static_assert(static_cast<int>(2.9) == 2, "float to integer conversion");
static_assert(samples[2] == 3.5, "floating array element");
static_assert(measure.get() == 2.25, "constexpr float member");

int main() {
    std::printf("%.2f %.2f %d %.2f\n", twice(1.5), accumulate(), static_cast<int>(2.9), measure.get());
}
