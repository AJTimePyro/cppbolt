#include <cmath>
#include <cstdio>
#include <cerrno>

static void report(const char* name, double value, int error) {
    const char* text = "none";
    if (error == EDOM) text = "EDOM";
    else if (error == ERANGE) text = "ERANGE";
    else if (error != 0) text = "other";
    std::printf("%s errno=%s finite=%d\n", name, text, (int)std::isfinite(value));
}

volatile double v_neg = -1.0;
volatile double v_zero = 0.0;
volatile double v_big = 1000.0;
volatile double v_huge = 1.5e308;
volatile int v_shift = 2000;

int main() {
    double r;
    errno = 0; r = std::sqrt(v_neg); report("sqrt", r, errno);
    errno = 0; r = std::log(v_zero); report("log", r, errno);
    errno = 0; r = std::exp(v_big); report("exp", r, errno);
    errno = 0; r = std::pow(v_neg, 0.5); report("pow", r, errno);
    errno = 0; r = std::ldexp(1.0, v_shift); report("ldexp", r, errno);
    errno = 0; r = std::hypot(v_huge, v_huge); report("hypot", r, errno);
    errno = 0; r = std::fabs(v_neg); report("fabs", r, errno);
    return 0;
}
