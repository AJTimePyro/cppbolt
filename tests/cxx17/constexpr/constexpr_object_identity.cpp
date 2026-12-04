#include <cstdio>

struct Part { int x; constexpr Part(int value) : x(value) {} };
struct Nested { Part part; constexpr Nested(int value) : part(value) {} };

struct Base { int x; constexpr Base(int value) : x(value) {} };
struct Derived : Base {
    int y;
    constexpr Derived(int first, int second) : Base(first), y(second) {}
};

constexpr Part original(3);
constexpr Part copied = original;
constexpr Nested nested(4);
constexpr Derived derived(1, 2);

static_assert(copied.x == 3, "copy of a constexpr object");
static_assert(nested.part.x == 4, "nested subobject identity");
static_assert(derived.x == 1 && derived.y == 2, "base and member subobjects");

int main() {
    std::printf("%d %d %d %d\n", copied.x, nested.part.x, derived.x, derived.y);
}
