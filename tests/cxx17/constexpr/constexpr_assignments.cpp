#include <cstdio>

constexpr int chained() {
    int x = 0;
    int y = 0;
    x = y = 5;
    return x + y;
}

constexpr int compound() {
    int x = 2;
    return (x += 3) * x;
}

constexpr int nested() {
    int x = 1;
    return (x = 3) + x * 2;
}

constexpr int increments() {
    int x = 1;
    int old = x++;
    int fresh = ++x;
    return old * 100 + fresh * 10 + x;
}

constexpr int ternary() {
    int x = 0;
    int y = true ? (x = 4) : (x = 9);
    return y * 10 + x;
}

struct Counter {
    int value;
    constexpr Counter(int n) : value(n) {}
    constexpr int bump(int n) {
        value += n;
        return value;
    }
};

constexpr int member() {
    Counter c(1);
    c.bump(4);
    return c.value;
}

constexpr int array_element() {
    int a[3] = {1, 2, 3};
    a[1] = 9;
    return a[1];
}

constexpr int pointer_walk() {
    int a[3] = {1, 2, 3};
    int* p = a;
    ++p;
    --p;
    ++p;
    return *p;
}

constexpr int conditional() {
    int x = 0;
    if (x = 2) {
        x += 3;
    }
    return x;
}

static_assert(chained() == 10, "chained assignment");
static_assert(compound() == 25, "compound assignment");
static_assert(nested() == 9, "assignment in a value expression");
static_assert(increments() == 133, "post and pre increment");
static_assert(ternary() == 44, "assignment in a ternary");
static_assert(member() == 5, "assignment through this");
static_assert(array_element() == 9, "array element assignment");
static_assert(pointer_walk() == 2, "pointer increment and decrement");
static_assert(conditional() == 5, "assignment in a condition");

int main() {
    std::printf("%d %d %d %d %d %d %d %d %d\n", chained(), compound(), nested(),
                increments(), ternary(), member(), array_element(), pointer_walk(),
                conditional());
}
