#include <iomanip>
#include <iostream>
#include <string>

void show_input() {
    signed char mark = '?';
    unsigned char space = '?';
    char letters[4];
    std::string rest;
    unsigned short octal = 0;
    unsigned long long largest = 0;
    bool truth = false;

    std::cin >> std::ws >> std::noskipws >> mark >> space;
    std::cin >> std::skipws >> std::setw(4) >> letters >> rest;
    std::cin >> std::oct >> octal >> std::dec >> largest >> truth;
    std::cout << mark << '[' << space << "] " << letters << ':' << rest
              << ' ' << octal << ' ' << largest << ' ' << truth << ' ' << std::cin.fail() << '\n';
}

void show_padding() {
    std::cout << std::setiosflags(std::ios_base::showpos) << std::internal
              << std::setw(5) << std::setfill('.') << -7 << ' ';
    std::cout << std::left << std::setw(5) << (short)7 << ' ';
    std::cout << std::resetiosflags(std::ios_base::showpos) << std::right
              << std::showpoint << std::setprecision(3) << 4.0 << '\n';
}

int main() {
    show_input();
    show_padding();
}
