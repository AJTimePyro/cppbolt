#include <cstdio>
#include <cstdarg>

typedef int (*fp_t)(int, ...);

int vsum(int n, ...) {
    va_list ap;
    va_start(ap, n);
    int s = 0;
    for (int i = 0; i < n; i++) s += va_arg(ap, int);
    va_end(ap);
    return s;
}

int passthrough(fp_t p, int n, ...) {
    va_list ap;
    va_start(ap, n);
    int s = 0;
    for (int i = 0; i < n; i++) s += va_arg(ap, int);
    va_end(ap);
    return s;
}

int main() {
    fp_t p = vsum;
    std::printf("%d\n", p(2, 3, 4));
    std::printf("%d\n", p(4, 1, 2, 3, 4));
    std::printf("%d\n", passthrough(vsum, 3, 5, 6, 7));
    return 0;
}
