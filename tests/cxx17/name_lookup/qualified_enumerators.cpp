#include <cstdio>

namespace ns {
enum E { A = 3, B = 5 };
enum class F { C = 7 };
enum Color { Red = 1, Green = 2 };
}

using ns::Green;

int take(ns::E e) { return (int)e; }

int main() {
    std::printf("%d %d %d %d\n", ns::B, ns::A, ns::E::A, ns::F::C);
    std::printf("%d %d\n", Green, ns::Red);
    ns::E e = static_cast<ns::E>(5);
    std::printf("%d %d\n", take(e), (int)e);
    ns::Color c = ns::Green;
    switch (c) {
        case ns::Red: std::printf("red\n"); break;
        case ns::Green: std::printf("green\n"); break;
    }
    return 0;
}
