#include <iostream>

void show_state() {
    std::cout << std::cin.gcount() << ' ' << std::cin.eof() << std::cin.fail() << '\n';
}

int main() {
    char line[4] = {'?', '?', '?', 0};
    std::cin.read(line, 0);
    show_state();

    std::cin.getline(line, 0, ':');
    std::cout << (int)(unsigned char)line[0] << ' ';
    show_state();

    std::cin.getline(line, sizeof(line), ':');
    std::cout << line << ' ';
    show_state();
    std::cin.get(line, sizeof(line));
    std::cout << line << ' ';
    show_state();

    std::cin.clear();
    std::cin.read(line, 1);
    std::cout << (int)(unsigned char)line[0] << ' ';
    show_state();
}
