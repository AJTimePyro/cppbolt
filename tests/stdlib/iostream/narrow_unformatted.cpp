#include <iomanip>
#include <iostream>

int main() {
    char bytes[6] = {'?', '?', '?', '?', '?', 0};
    std::cin.read(bytes, 2);
    std::cout.write(bytes, std::cin.gcount()) << ' ';
    std::cout << std::setw(3);
    std::cout.write("=", 1) << 'X' << '\n';

    std::cin.get(bytes, 4, '|');
    std::cout << std::cin.fail() << std::cin.gcount();
    std::cin.clear();
    std::cout << (char)std::cin.get() << ' ';
    std::cin.get(bytes, 4, '|');
    std::cout << bytes << ' ' << std::cin.gcount() << (char)std::cin.get() << '\n';

    std::cin.getline(bytes, 1);
    std::cout << std::cin.fail() << std::cin.gcount() << ' ';
    std::cin.getline(bytes, 1);
    std::cout << std::cin.fail() << std::cin.gcount() << ' ';
    std::cin.clear();
    std::cin.getline(bytes, 2);
    std::cout << bytes << ' ' << std::cin.gcount() << '\n';

    std::cin.getline(bytes, 4);
    std::cout << bytes << ' ' << std::cin.fail() << std::cin.gcount() << '\n';
    std::cin.clear();
    std::cin.read(bytes, 4);
    std::cout.write(bytes, std::cin.gcount()) << ' ' << std::cin.get() << '\n';

    std::cin.read(bytes, 5);
    std::cout.write(bytes, std::cin.gcount()) << ' ' << std::cin.eof() << std::cin.fail() << '\n';
}
