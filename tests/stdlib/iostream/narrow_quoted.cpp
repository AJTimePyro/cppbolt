#include <iomanip>
#include <iostream>
#include <string>

int main() {
    std::string text;
    std::cin.ignore(1);
    std::cin >> std::quoted(text);
    std::cout << std::setfill('.') << std::setw(22) << std::quoted(text)
              << ' ' << std::cin.gcount() << '\n';

    std::cin >> std::quoted(text, '|', '!');
    std::cout << text << ' ' << std::quoted(text, '|', '!') << '\n';

    std::cin >> std::setw(3) >> std::quoted(text);
    const std::string& constant = text;
    std::cout << std::quoted(constant) << ' ';
    std::cin >> text;
    std::cout << text << ' ' << std::quoted("literal") << '\n';

    auto quoted_text = std::quoted(constant);
    text = "replacement";
    std::cout << quoted_text << '\n';

    std::cin >> std::quoted(text);
    std::cout << std::quoted(text) << ' ' << std::cin.fail() << '\n';

    std::cin >> std::quoted(text);
    std::cout << text << ' ' << std::cin.eof() << std::cin.fail() << '\n';
}
