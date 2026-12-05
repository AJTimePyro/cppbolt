#include <cstdio>
struct Box { int n; };
Box box(int n) { Box b{n}; return b; }
int id(int n) { return n; }
int main() {
    int sum = id(id(id(2)) + 3);
    int member = id(box(id(4)).n);
    std::printf("%d %d\n", sum, member);
}
