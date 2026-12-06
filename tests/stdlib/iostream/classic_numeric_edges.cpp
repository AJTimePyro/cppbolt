#include <iomanip>
#include <iostream>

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
}
