#include <cstdio>

struct Box {
    [[nodiscard]] int get() const { return 42; }
    [[__nodiscard__]] int get2() const { return 8; }
};

[[nodiscard]] int compute() { return 50; }

int main() {
    Box b;
    int sum = b.get() + b.get2() + compute();
    std::printf("%d\n", sum);
    return sum == 100 ? 0 : 1;
}
