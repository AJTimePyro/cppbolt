#include <cmath>
#include <cstdio>
#include <cfenv>

int main() {
    std::fesetround(FE_DOWNWARD);
    std::printf("lround-ignores-mode=%ld %ld %lld\n",
        std::lround(2.5), std::lround(-2.5), std::llround(2.5));
    std::fesetround(FE_TONEAREST);

    std::printf("ties-away=%ld %ld %lld %lld\n",
        std::lround(0.5), std::lround(-0.5), std::llround(2.5), std::llround(-2.5));
    std::printf("suffixes=%ld %ld %lld %lld\n",
        std::lroundf(1.5f), std::lroundl(-1.5L), std::llroundf(1.5f), std::llroundl(-1.5L));
    std::printf("integers=%ld %lld\n", std::lround(7), std::llround(8));

    std::printf("llrint-range=%d\n", (int)(std::llrint(1e30) == -9223372036854775807LL - 1));
    std::printf("llround-range=%d\n", (int)(std::llround(1e30) == -9223372036854775807LL - 1));
    std::printf("llrint-inf=%d\n", (int)(std::llrint(INFINITY) == -9223372036854775807LL - 1));
    std::printf("llround-nan=%d\n", (int)(std::llround(NAN) == -9223372036854775807LL - 1));

    std::printf("lrint-range survives\n");
    std::lrint(1e30);
    std::lround(1e30);
    return 0;
}
