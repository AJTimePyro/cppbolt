#include <iostream>
#include <iomanip>
#include <string>
int main() {
    bool b = false;
    unsigned n = 0;
    short h = 0;
    float f = 0.0f;
    void* pointer = nullptr;
    std::string token;
    std::cin >> std::boolalpha >> b >> std::setbase(0) >> n >> std::hex >> h >> f >> pointer >> std::setw(3) >> token;
    std::ios_base::fmtflags saved = std::cout.flags();
    std::cout << std::boolalpha << b << ' ' << n << ' ' << h << ' ' << f << ' ' << token << '\n';
    std::cout << std::hex << std::showbase << std::uppercase << std::internal << std::setfill('*')
              << std::setw(10) << (unsigned)42 << ' ' << std::oct << (unsigned)42 << '\n';
    std::cout << std::dec << std::showpos << std::scientific << std::setprecision(2)
              << std::setw(13) << 2.5 << '\n';
    std::cout << std::noshowpos << std::nouppercase << std::hexfloat << 1.25 << '\n';
    std::cout << std::fixed << std::setprecision(1) << std::setw(7) << 9.95 << '\n';
    std::cout.flags(saved);
    std::cout << pointer << ' ' << nullptr << '\n';
}
