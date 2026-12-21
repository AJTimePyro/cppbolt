#include <iomanip>
#include <iostream>
#include <string>

int main() {
    std::cin.ignore(3);
    std::cout << std::cin.gcount() << ' ';
    std::cout << (char)std::cin.peek() << ' ' << std::cin.gcount() << '\n';

    char c = '?';
    std::cin.get(c);
    int number = 7;
    std::cin >> number;
    std::cout << c << ' ' << number << ' ' << std::cin.fail()
              << ' ' << std::cin.gcount() << '\n';
    std::cin.clear();

    double value = 0;
    std::cin >> value;
    std::string remainder;
    std::getline(std::cin, remainder, '|');
    std::cout << value << '[' << remainder << "] " << std::cin.gcount() << '\n';

    long long limit = 0;
    std::cin >> limit;
    std::cout << limit << ' ' << std::cin.fail() << ' ' << std::cin.eof() << '\n';
    std::cout << std::setw(4) << std::endl << 'x' << '\n';
    std::cout << (std::cin.tie() == &std::cout) << (std::cerr.tie() == &std::cout) << '\n';
    bool was_synced = std::ios_base::sync_with_stdio(false);
    bool was_unsynced = std::ios_base::sync_with_stdio(true);
    std::cout << was_synced << was_unsynced << '\n';
}
