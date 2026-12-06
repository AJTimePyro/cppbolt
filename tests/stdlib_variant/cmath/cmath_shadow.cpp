#include <cstdio>

namespace local {
double sqrt(double v) { return v - 1.0; }
}

int main() {
    double value = 10.0;
    std::printf("%d\n", (int)local::sqrt(value));
    return 0;
}
