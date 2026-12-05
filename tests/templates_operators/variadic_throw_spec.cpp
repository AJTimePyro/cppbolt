#include <cstdio>

template <typename... Ts>
void f(int x) {
    std::printf("dynamic throw: %d\n", x);
}

template <typename... Ts>
void g() noexcept {
    std::printf("empty throw\n");
}

int main() {
    f<int, double>(123);
    g<char>();
    return 0;
}
