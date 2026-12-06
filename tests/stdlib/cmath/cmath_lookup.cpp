#include <cmath>
#include <cstdio>

namespace mine {
double sqrt(double v) { return v + 1000.0; }
}

static double sqrt(int v) { return v + 2000.0; }

int main() {
    std::printf("%d\n", (int)mine::sqrt(4.0));
    std::printf("%d\n", (int)std::sqrt(4.0));
    std::printf("%d\n", (int)sqrt(2));
    return 0;
}
