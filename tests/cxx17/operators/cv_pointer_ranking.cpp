#include <cstdio>

int f(int*) {
    return 1;
}
int f(const int*) {
    return 2;
}
int f(void*) {
    return 3;
}

const void* pick(const void* p) {
    std::printf("const void*");
    return p;
}
void* pick(void* p) {
    std::printf("void*");
    return p;
}

int t(const int*) {
    return 10;
}
int t(void*) {
    return 20;
}

int main() {
    int n = 0;
    char buf[4] = "abc";
    const char* cs = "x";
    void* v = &n;
    std::printf("%d %d\n", f(&n), f(v));
    pick(buf);
    std::printf("\n");
    pick(&n);
    std::printf("\n");
    pick(cs);
    std::printf("\n");
    std::printf("%d\n", t(&n));
}
