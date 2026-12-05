#include <cstdio>
int main() {
    int x = 0;
    if (1)
        if (0) x = 1;
        else x = 2;
    if (0)
        if (1) x = 10;
        else x = 20;
    std::printf("%d\n", x);
    return 0;
}
