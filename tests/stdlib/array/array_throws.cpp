#include <array>
#include <stdexcept>
#include <cstdio>

int main() {
    try { std::array<int, 3> a{1, 2, 3}; (void)a.at(9); std::printf("at=no-throw\n"); }
    catch (const std::out_of_range&) { std::printf("at=oor\n"); }
    try { std::array<int, 0> a{}; (void)a.at(0); std::printf("at0=no-throw\n"); }
    catch (const std::out_of_range&) { std::printf("at0=oor\n"); }
    std::array<int, 3> b{1, 2, 3};
    std::printf("valid=%d survived\n", b.at(1));
    return 0;
}
