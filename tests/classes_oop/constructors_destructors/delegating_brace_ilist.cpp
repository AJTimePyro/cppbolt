// A brace delegating mem-init list-initializes through the
// initializer_list constructor, as in clang++.
#include <cstdio>
#include <initializer_list>

struct A {
    int n = 0;
    int s = 0;
    A(std::initializer_list<int> il) {
        n = static_cast<int>(il.size());
        for (int x : il) s += x;
    }
    A() : A{1, 2, 3} {}
};

int main() {
    A a;
    std::printf("%d %d\n", a.n, a.s);
}
