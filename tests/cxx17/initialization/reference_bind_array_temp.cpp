#include <cstdio>

void by_value(const char *h) {
    std::printf("value %s\n", h);
}

void by_const_ref(const char *const &h) {
    std::printf("ref %s\n", h);
}

int main() {
    const char lit[6] = "hello";
    by_value(lit);
    by_const_ref(lit);
}
