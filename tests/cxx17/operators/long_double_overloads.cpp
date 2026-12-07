#include <cstdio>

int pick(float) { return 1; }
int pick(double) { return 2; }
int pick(long double) { return 3; }

int common(float) { return 1; }
int common(double) { return 2; }
int common(long double) { return 3; }

int main() {
    float f = 1.5f;
    double d = 2.5;
    long double ld = 3.5L;

    std::printf("%d %d %d\n", pick(1.0f), pick(1.0), pick(1.0L));
    std::printf("%d %d %d\n", pick(f), pick(d), pick(ld));
    std::printf("%d %d %d\n", common(f + ld), common(d + ld), common(1 + ld));
    std::printf("%d %d\n", common(f + d), common(1 + f));

    long double sum = 0.0L;
    sum += d;
    sum += f;
    sum += 2;
    std::printf("%.2f\n", (double)sum);
    std::printf("%d %d\n", (int)(ld > d), (int)(f < ld));
    return 0;
}
