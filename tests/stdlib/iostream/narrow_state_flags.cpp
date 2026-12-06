#include <iostream>

int main() {
    std::ios_base::iostate eof = std::ios_base::eofbit;
    std::cin.setstate(eof);
    std::cout << std::cin.good() << std::cin.eof() << std::cin.fail()
              << static_cast<bool>(std::cin) << '\n';

    std::cin.setstate(std::ios_base::badbit);
    std::cout << std::cin.bad() << std::cin.fail() << '\n';
    std::cin.clear(std::ios_base::failbit);
    std::cout << (std::cin.rdstate() == std::ios_base::failbit)
              << std::cin.eof() << std::cin.bad() << '\n';

    char byte = '?';
    std::cin.get(byte);
    std::cout << byte << ' ' << std::cin.gcount() << '\n';
    std::cin.clear();
    std::cin.get(byte);
    std::cout.setstate(std::ios_base::badbit);
    std::cout << "hidden";
    bool bad = std::cout.bad();
    std::cout.clear();
    std::cout << byte << ' ' << bad << std::cout.good() << '\n';
}
