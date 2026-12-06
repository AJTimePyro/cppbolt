#include <cmath>
#include <cstdio>

namespace outer {
namespace inner {
double sqrt(double v) { return v * 2.0; }
}
}

static double sqrt(long v) { return (double)(v + 300); }

int main() {
    double base = 6.0;
    std::printf("%d\n", (int)outer::inner::sqrt(base));
    std::printf("%d\n", (int)std::sqrt(base));
    std::printf("%d\n", (int)sqrt(5L));
    return 0;
}
