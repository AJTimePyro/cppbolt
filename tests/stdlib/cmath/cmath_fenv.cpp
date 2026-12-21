#include <cstdio>
#include <cfenv>

int main() {
    std::printf("default=%d\n", (int)(std::fegetround() == FE_TONEAREST));

    int set_down = std::fesetround(FE_DOWNWARD);
    std::printf("set-down=%d down=%d\n", set_down == 0, (int)(std::fegetround() == FE_DOWNWARD));
    int set_up = std::fesetround(FE_UPWARD);
    std::printf("set-up=%d up=%d\n", set_up == 0, (int)(std::fegetround() == FE_UPWARD));
    int set_zero = std::fesetround(FE_TOWARDZERO);
    std::printf("set-zero=%d zero=%d\n", set_zero == 0, (int)(std::fegetround() == FE_TOWARDZERO));

    int set_bad = std::fesetround(12345);
    std::printf("set-invalid=%d unchanged=%d\n",
        set_bad != 0, (int)(std::fegetround() == FE_TOWARDZERO));

    fenv_t saved;
    std::fegetenv(&saved);
    std::fesetround(FE_UPWARD);
    std::fesetenv(&saved);
    std::printf("env-roundtrip=%d\n", (int)(std::fegetround() == FE_TOWARDZERO));

    fenv_t held;
    std::fesetround(FE_DOWNWARD);
    std::feholdexcept(&held);
    std::fesetround(FE_TONEAREST);
    std::feupdateenv(&held);
    std::printf("hold-update=%d\n", (int)(std::fegetround() == FE_DOWNWARD));

    std::feupdateenv(FE_DFL_ENV);
    std::printf("default-env=%d\n", (int)(std::fegetround() == FE_TONEAREST));

    int clear = std::feclearexcept(FE_ALL_EXCEPT);
    int test = std::fetestexcept(FE_ALL_EXCEPT);
    int raise = std::feraiseexcept(FE_ALL_EXCEPT);
    std::printf("clear=%d test=%d raise=%d\n", clear, test, raise);
    std::feclearexcept(FE_ALL_EXCEPT);

    fexcept_t flag = 1;
    int get_flag = std::fegetexceptflag(&flag, FE_ALL_EXCEPT);
    int set_flag = std::fesetexceptflag(&flag, FE_ALL_EXCEPT);
    std::printf("get-flag=%d set-flag=%d\n", get_flag, set_flag);
    return 0;
}
