#include <cstdio>

struct S {
    int id;
    S(int i) : id(i) { std::printf("S(%d) ", id); }
    S(const S& o) : id(o.id + 10) { std::printf("C(%d->%d) ", o.id, id); }
    ~S() noexcept(false) {
        std::printf("~S(%d) ", id);
        if (id == 1) throw 42;
    }
};

void callee_noexcept(S a) noexcept {
    std::printf("in_f(%d) ", a.id);
}

int take_mut(S a) {
    a.id = 99;
    return a.id;
}

int step(S a) {
    std::printf("step(%d) ", a.id);
    return a.id;
}

int join(int x, S b) {
    std::printf("join(%d,%d) ", x, b.id);
    return x + b.id;
}

int main() {
    try {
        callee_noexcept(S(1));
    } catch (int e) {
        std::printf("caught=%d ", e);
    }
    {
        S x(2);
        take_mut(x);
        std::printf("x=%d ", x.id);
    }
    join(step(S(3)), S(4));
    std::printf("end\n");
    return 0;
}
