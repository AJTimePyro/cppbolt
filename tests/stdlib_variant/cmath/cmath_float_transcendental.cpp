#include <math.h>
#include <cstdio>

static float apply(float (*fn)(float), float x) { return fn(x); }

int main() {
    float values[4] = {0.25f, 0.5f, 1.0f, 2.0f};
    for (int i = 0; i < 4; i++) {
        float v = values[i];
        std::printf("%.6f %.6f %.6f\n", apply(sinf, v), apply(cosf, v), apply(tanf, v));
    }
    std::printf("%.6f %.6f %.6f\n", expf(1.0f), logf(10.0f), powf(3.0f, 4.0f));
    std::printf("%.6f %.6f\n", pow(2.0f, 0.5f), pow(2, 0.5f));
    std::printf("%d %d\n", (int)sizeof(pow(1.5f, 2)), (int)sizeof(pow(1.5f, 2.0f)));
    return 0;
}
