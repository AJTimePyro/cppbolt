#include <cstdio>
#include <iomanip>
#include <iostream>
#include <string>

using namespace std;

int main() {
    int marker = std::cin.peek();
    if (getchar() != marker) return 1;

    char delimiter;
    std::cin.get(delimiter);
    std::cin.peek();
    std::cin.putback(delimiter);
    std::string text;
    std::cin >> std::quoted(text, delimiter, '!');
    std::streamsize count = std::cin.gcount();

    std::cin.setstate(std::ios_base::eofbit);
    std::cin.unget();
    char closing = (char)std::cin.get();
    char tail = (char)std::cin.get();

    std::cout.setstate(std::ios_base::badbit);
    std::cout << "hidden";
    std::cout.clear();
    std::cout << std::quoted(text, delimiter, '!') << ' '
              << count << ' ' << closing << tail << '\n';
}
