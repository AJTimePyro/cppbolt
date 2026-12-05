#include <iomanip>
#include <iostream>

struct Banner {
    const char* message;
    Banner(const char* text) : message(text) {
        std::cout << std::setfill('*') << std::setw(3) << 1 << '\n';
    }
    ~Banner() { std::cout << message << std::endl; }
};

Banner last("last");
Banner first("first");

int main() {
    std::cout << std::setw(3) << 7 << '\n';
}
