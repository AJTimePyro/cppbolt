#include <cstddef>
#include <cstdio>

struct P {
    int* p;
    P(int* q) : p(q) {}
};

struct N {
    bool got_null;
    N(std::nullptr_t) : got_null(true) {}
};

void take(P x) { std::printf("take %d\n", x.p == nullptr); }
void take_n(N n) { std::printf("take_n %d\n", (int)n.got_null); }

int main() {
    P a(nullptr);
    a = nullptr;
    std::printf("a %d\n", a.p == nullptr);
    take(nullptr);
    N n(nullptr);
    std::printf("n %d\n", (int)n.got_null);
    take_n(nullptr);
    P* pp = nullptr;
    std::printf("pp %d\n", pp == nullptr);
    bool b = nullptr;
    std::printf("b %d\n", (int)b);
}
