#include <cstdio>

const double const_global = 3.5;

int main() {
    long long a = 9000000000000000000LL;
    long long b = 123456789012345LL;
    long long sum = a + b;
    long long diff = a - b;
    long long div = a / 1000000000LL;

    std::printf("sum high: %lld\n", sum / 1000000000000LL);
    std::printf("diff high: %lld\n", diff / 1000000000000LL);
    std::printf("div: %lld\n", div);

    // ~ on a 64-bit operand keeps all 64 bits, and unary - on a
    // const-qualified global uses floating-point negation.
    std::printf("bitnot: %lld %lld\n", (long long)(~0ULL), ~0LL);
    std::printf("bitnot mask: %lld\n", (long long)(~(unsigned long long)0x80000000));
    std::printf("neg const: %g\n", -const_global);
    return 0;
}
