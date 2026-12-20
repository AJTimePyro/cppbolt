#include <cstdio>

double free_vd(int, ...) {
    return 2.5;
}

int free_const(int, ...) {
    return 42;
}

struct M {
    double g(int, ...) { return 3.5; }
    int h(int, ...) { return 42; }
};

// Extras passed through `...` stay on the operand stack below the result and
// are discarded by the `return` that follows the call.
double call_free_double() {
    return free_vd(1, 2);
}

int call_free_int() {
    return free_const(4, 5, 6);
}

double call_member_double(M m) {
    return m.g(1, 2);
}

int call_member_int(M m) {
    return m.h(4, 5, 6);
}

int main() {
    M m;
    std::printf(
        "%.1f %d %.1f %d\n",
        call_free_double(),
        call_free_int(),
        call_member_double(m),
        call_member_int(m));
    return 0;
}
