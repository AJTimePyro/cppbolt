#include <iomanip>
#include <iostream>
#include <string>

void test_recovery() {
    char c;
    std::cin.get(c);
    double invalid = 8;
    std::cin >> invalid;
    std::cout << c << ' ' << invalid << ' ' << std::cin.fail()
              << ' ' << std::cin.gcount() << '\n';
    std::cin.clear();

    std::string text;
    std::getline(std::cin, text, ':');
    std::cout << '[' << text << "] " << std::cin.gcount() << '\n';
    int maximum;
    long long minimum;
    std::cin >> maximum >> minimum;
    std::cout << maximum << ' ' << minimum << ' ' << std::cin.eof() << '\n';
}

int main() {
    test_recovery();
    std::cout << std::setfill('*') << std::setw(7) << std::fixed
              << std::setprecision(2) << -0.0 << '\n';
    std::ostream* previous = std::cin.tie(nullptr);
    std::ostream* cleared = std::cin.tie(previous);
    std::cout << (previous == &std::cout) << (cleared == nullptr)
              << (std::cin.tie() == &std::cout) << '\n';
}
