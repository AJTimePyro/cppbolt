#include <cstdio>

int main() {
    long double a = 1.0;
    long double b{2.0};
    double c = 1.0L;
    double d{2.5L};
    float e{1.5L};
    std::printf("%.1f %.1f %.1f %.1f %.1f\n",
        (double)a, (double)b, c, d, (double)e);

    long double f = 3.25L;
    float g = (float)f;
    std::printf("%.2f\n", (double)g);
    return 0;
}
