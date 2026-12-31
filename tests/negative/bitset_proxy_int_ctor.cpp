#include <bitset>
#include <cstdio>

int main() {
    std::bitset<8>::reference r(3);
    std::printf("%d\n", (int)r);
    return 0;
}
