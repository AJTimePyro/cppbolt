#include <cstdio>

struct S {
    int id;
    S(int i) : id(i) { std::printf("+%d ", id); }
    ~S() { std::printf("-%d ", id); }
};

void f_break() {
    for (S s(1); true; ) break;
    std::printf("after_break ");
}

void f_continue() {
    int n = 0;
    for (S s(2); n < 2; n++) {
        if (n == 0) continue;
        std::printf("body ");
    }
    std::printf("after_continue ");
}

void f_nested() {
    int i = 0;
    for (S outer(3); i < 2; i++) {
        for (S inner(4); false; ) { }
        std::printf("| ");
    }
    std::printf("after_nested ");
}

void f_switch() {
    for (S s(5); true; ) {
        switch (s.id) {
        case 5:
            std::printf("case ");
            break;
        }
        std::printf("still_in_loop ");
        break;
    }
    std::printf("after_switch ");
}

int f_return() {
    for (S s(6); true; ) {
        std::printf("returning ");
        return s.id;
    }
    return 0;
}

void f_throw() {
    try {
        for (S s(7); true; ) {
            throw s.id;
        }
    } catch (int e) {
        std::printf("caught=%d ", e);
    }
    std::printf("after_throw ");
}

void f_ref_temp() {
    for (const S& r = S(8); false; ) {
        std::printf("%d ", r.id);
    }
    std::printf("after_ref_temp ");
}

void f_order() {
    S a(9);
    for (S b(10); false; ) { }
    S c(11);
    std::printf("after_order ");
}

int main() {
    f_break();
    f_continue();
    f_nested();
    f_switch();
    std::printf("r=%d ", f_return());
    f_throw();
    f_ref_temp();
    f_order();
    std::printf("end\n");
    return 0;
}
