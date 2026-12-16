#include <cstdio>

int main() {
    char c[] = "hey";
    const char d[] = "hi";
    std::printf("%d %s %d %s\n", (int)sizeof(c), c, (int)sizeof(d), d);
}
