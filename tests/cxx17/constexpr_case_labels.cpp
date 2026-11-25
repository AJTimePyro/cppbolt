#include <cstdio>

enum Color { Red = 1, Green = 2, Blue = 3 };

constexpr int classify(int x) {
    switch (x) {
        case sizeof(int): return 40;
        case Green: return 20;
        default: return 0;
    }
}

int main() {
    std::printf("%d %d %d\n", classify(4), classify(2), classify(9));
}
