#include <iomanip>
#include <iostream>
#include <string.h>

int main() {
    double rounded = 0;
    float largest = 0;
    std::cin >> rounded >> largest;
    std::cout << std::hexfloat << rounded << ' ' << largest << ' ' << std::cin.fail() << '\n';

    int integer = 0;
    std::cin.setf(std::ios_base::hex);
    std::cin >> integer;
    std::cout << integer << '\n';

    std::cout << std::internal << std::setfill('_') << std::setw(13) << 1.25 << '\n';
    std::cout << std::defaultfloat << std::setprecision(6) << 999999.5 << ' ' << 0.00009999999 << '\n';

    double below_boundary = 99999.99999999999;
    std::cout << std::scientific << std::setprecision(17) << below_boundary << ' '
              << std::defaultfloat << below_boundary << '\n';

    unsigned char negative_nan_bits[] = {0, 0, 0, 0, 0, 0, 248, 255};
    double negative_nan;
    memcpy(&negative_nan, negative_nan_bits, sizeof(negative_nan));
    std::cout << negative_nan << ' ' << std::scientific << negative_nan << ' '
              << std::fixed << negative_nan << ' ' << std::hexfloat << negative_nan << '\n';
}
