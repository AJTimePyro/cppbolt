#include <cstdio>
#include <cstdarg>

struct P {
    int x;
    int y;
};

int sum(int n, ...) {
    va_list ap;
    va_start(ap, n);
    int s = 0;
    for (int i = 0; i < n; i++) s += va_arg(ap, int);
    va_end(ap);
    return s;
}

double mix(int n, ...) {
    va_list ap;
    va_start(ap, n);
    double d = va_arg(ap, double);
    int i = va_arg(ap, int);
    const char* p = va_arg(ap, const char*);
    va_list copy;
    va_copy(copy, ap);
    long long ll = va_arg(copy, long long);
    va_end(copy);
    va_end(ap);
    return d + i + (p ? 1 : 0) + (double)ll;
}

int promoted(int n, ...) {
    va_list ap;
    va_start(ap, n);
    int a = va_arg(ap, int);
    int b = va_arg(ap, int);
    double c = va_arg(ap, double);
    va_end(ap);
    return a + b + (int)c;
}

int structs(int n, ...) {
    va_list ap;
    va_start(ap, n);
    P p = va_arg(ap, P);
    va_end(ap);
    return p.x * 10 + p.y;
}

int rec(int n, ...) {
    va_list ap;
    va_start(ap, n);
    int first = va_arg(ap, int);
    va_end(ap);
    if (n <= 1) return first;
    return first + rec(n - 1, 100, 200);
}

int main() {
    char c = 3;
    short sh = 4;
    float fl = 5.9f;
    P p{7, 2};
    std::printf("%d\n", sum(3, 10, 20, 30));
    std::printf("%.1f\n", mix(0, 2.5, 4, "x", 8LL));
    std::printf("%d\n", promoted(0, c, sh, fl));
    std::printf("%d\n", structs(0, p));
    std::printf("%d\n", rec(3, 1, 2));
    return 0;
}
