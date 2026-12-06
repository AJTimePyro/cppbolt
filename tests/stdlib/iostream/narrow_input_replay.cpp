#include <cstdio>
#include <iostream>

int main() {
    int first = std::cin.get();
    int ahead = std::cin.peek();
    std::cin.unget();
    int replay = std::getchar();
    int second = std::cin.get();
    int synced = std::cin.sync();
    std::cout << (char)first << (char)ahead << (char)replay << (char)second
              << ' ' << synced << std::cin.gcount() << '\n';

    std::cin.putback((char)second);
    int number = -1;
    int scanned = std::scanf("%d", &number);
    std::cout << number << ' ' << scanned << ' ' << std::cin.gcount() << '\n';

    std::cin.ignore(1);
    int last = std::cin.get();
    std::cin.peek();
    bool eof = std::cin.eof();
    std::cin.unget();
    std::cout << (char)last << (char)std::cin.get() << ' ' << eof << std::cin.fail() << '\n';
}
