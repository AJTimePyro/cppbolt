#include <cstdio>

#define LOG(fmt, ...) std::printf(fmt, __VA_ARGS__)
#define SUM(first, ...) (first + (0 __VA_ARGS__))
#define STR(...) #__VA_ARGS__
#define CAT(x, ...) x##__VA_ARGS__
#define NESTED(a, b) a * b
#define OUTER(...) NESTED(__VA_ARGS__)

int main() {
    LOG("%d %d\n", 1, 2);
    std::printf("%d\n", SUM(1, + 2 + 3));
    std::printf("%d\n", SUM(4));
    std::printf("[%s] [%s]\n", STR(a, b), STR());
    std::printf("%d %d\n", CAT(12, 34), CAT(56));
    std::printf("%d\n", OUTER(6, 7));
}
