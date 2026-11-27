#include <cstdio>
#include <utility>

struct A { int x; };

void swap(A& a, A& b) {
    int t = a.x;
    a.x = b.x;
    b.x = t;
}

struct Holder {
    int x;
    void swap(Holder& o) { x = o.x + 100; }
    void call(A& a, A& b) {
        using std::swap;
        swap(a, b);
    }
};

int main() {
    Holder h = {0};
    A a = {1}, b = {2};
    h.call(a, b);
    std::printf("%d %d\n", a.x, b.x);
}
