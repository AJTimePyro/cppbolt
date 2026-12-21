#include <cstdio>

struct Owner {
    int* p;
    Owner(int* q) : p(q) {}
    Owner(Owner&& o) : p(o.p) { o.p = nullptr; }
    ~Owner() {
        if (p) std::printf("del\n");
    }
};

Owner make() { return Owner(new int(1)); }

void thrower() { throw 7; }

void f() {
    Owner o = make();
    thrower();
}

int main() {
    for (int i = 0; i < 2; i++) {
        try {
            f();
        } catch (int) {
            std::printf("caught\n");
        }
    }
    return 0;
}
