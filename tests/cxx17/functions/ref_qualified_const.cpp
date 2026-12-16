#include <cstdio>

struct S {
    int get() const& { return 1; }
    int get() && { return 2; }
    int plain() const { return 3; }
};

struct OnlyConstRef {
    int f() const& { return 7; }
};

int main() {
    S s;
    const S cs;
    std::printf("lvalue=%d\n", s.get());
    std::printf("rvalue=%d\n", S().get());
    std::printf("const-lvalue=%d\n", cs.get());
    std::printf("plain=%d %d\n", s.plain(), S().plain());
    std::printf("only-constref-rvalue=%d\n", OnlyConstRef().f());
}
