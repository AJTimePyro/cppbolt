#include <cstdio>

struct Point {
    int x;
    constexpr Point(int value) : x(value) {}
    constexpr int get() const { return x; }
};

constexpr Point p(5);
static_assert(p.x == 5, "constructor fields");
static_assert(p.get() == 5, "constexpr member function");

struct Plain { int x; int y; };
constexpr Plain plain{2, 3};
static_assert(plain.x == 2 && plain.y == 3, "aggregate fields");

constexpr int values[] = {7, 8, 9};
static_assert(values[0] == 7 && values[2] == 9, "constexpr array subscript");

int main() {
    std::printf("%d %d %d %d\n", p.x, p.get(), plain.y, values[1]);
}
